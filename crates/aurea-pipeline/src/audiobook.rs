//! Export a converted bundle as a single audiobook file for players.
//!
//! FFmpeg remuxes `book.opus` into M4B (AAC) or MP3 (LAME), embedding the
//! chapters from `book.marks.json`, the book metadata and an optional cover.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use aurea_core::{BookMarks, CoreError, Id};
use aurea_store::Store;

const COVER_FILES: [&str; 4] = ["cover.jpg", "cover.png", "cover.jpeg", "cover.webp"];
const AUDIO_BITRATE: &str = "64k";

/// Target format of an audiobook export.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioFormat {
    M4b,
    Mp3,
}

impl AudioFormat {
    /// File extension without the leading dot.
    pub fn extension(self) -> &'static str {
        match self {
            Self::M4b => "m4b",
            Self::Mp3 => "mp3",
        }
    }

    /// Parses `m4b` or `mp3`, case-insensitively and with an optional dot.
    pub fn parse(value: &str) -> Option<Self> {
        let normalized = value.trim().to_ascii_lowercase();
        let normalized = normalized.strip_prefix('.').unwrap_or(&normalized);
        match normalized {
            "m4b" => Some(Self::M4b),
            "mp3" => Some(Self::Mp3),
            _ => None,
        }
    }

    /// Human-readable name of the format.
    pub fn label(self) -> &'static str {
        match self {
            Self::M4b => "M4B",
            Self::Mp3 => "MP3",
        }
    }
}

/// Result of exporting a converted bundle as an audiobook file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudiobookSummary {
    pub path: PathBuf,
    pub format: AudioFormat,
    pub bytes: u64,
    pub chapters: usize,
}

/// Exports the latest converted bundle of a book as `destination/<slug>.<ext>`.
pub fn export_audiobook(
    store: &Store,
    output_root: &Path,
    book_id: &Id,
    destination: &Path,
    format: AudioFormat,
    force: bool,
) -> Result<AudiobookSummary, CoreError> {
    let (_, source) = crate::export::bundle_dir(store, output_root, book_id)?;
    let opus = source.join("book.opus");
    if !opus.is_file() {
        return Err(CoreError::NotFound(format!(
            "book.opus is missing from {}",
            source.display()
        )));
    }
    let marks_path = source.join("book.marks.json");
    let raw = fs::read_to_string(&marks_path).map_err(|error| {
        CoreError::NotFound(format!(
            "book.marks.json is missing from {}: {error}",
            source.display()
        ))
    })?;
    let marks: BookMarks = serde_json::from_str(&raw).map_err(|error| {
        CoreError::Storage(format!("invalid marks {}: {error}", marks_path.display()))
    })?;

    let name = source
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "book".to_owned());
    let target = destination.join(format!("{name}.{}", format.extension()));
    fs::create_dir_all(destination)?;
    if target.exists() && !force {
        return Err(CoreError::Duplicate(format!(
            "{} already exists; use --force to replace it",
            target.display()
        )));
    }

    let cover = find_cover(&source);
    let token = Id::new().to_string();
    let metadata_path = destination.join(format!(".audiobook-{name}-{token}.ffmeta"));
    let temporary_output = destination.join(format!(
        ".audiobook-{name}-{token}.{}.tmp",
        format.extension()
    ));

    let result = (|| -> Result<(), CoreError> {
        fs::write(&metadata_path, ffmetadata(&marks))?;
        let ffmpeg = aurea_tts::find_binary("ffmpeg")?;
        let args = build_args(
            format,
            &opus,
            &metadata_path,
            cover.as_deref(),
            &temporary_output,
        );
        let output = Command::new(&ffmpeg)
            .args(&args)
            .output()
            .map_err(|error| CoreError::MissingDependency(format!("cannot run ffmpeg: {error}")))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let lines: Vec<&str> = stderr.lines().rev().take(5).collect();
            let tail = lines.into_iter().rev().collect::<Vec<_>>().join("\n");
            return Err(CoreError::Audio(format!("ffmpeg failed: {tail}")));
        }
        if !temporary_output.is_file() {
            return Err(CoreError::Audio(format!(
                "ffmpeg did not create {}",
                temporary_output.display()
            )));
        }
        publish(&temporary_output, &target, force)?;
        Ok(())
    })();
    let _ = fs::remove_file(&metadata_path);
    if let Err(error) = result {
        let _ = fs::remove_file(&temporary_output);
        return Err(error);
    }

    let bytes = fs::metadata(&target)?.len();
    Ok(AudiobookSummary {
        path: target,
        format,
        bytes,
        chapters: marks.chapters.len(),
    })
}

fn find_cover(source: &Path) -> Option<PathBuf> {
    COVER_FILES
        .into_iter()
        .map(|file| source.join(file))
        .find(|path| path.is_file())
}

fn publish(temporary: &Path, target: &Path, force: bool) -> Result<(), CoreError> {
    if target.exists() && !force {
        return Err(CoreError::Duplicate(format!(
            "{} already exists; use --force to replace it",
            target.display()
        )));
    }
    match fs::rename(temporary, target) {
        Ok(()) => Ok(()),
        Err(_error) if force && target.exists() => {
            fs::remove_file(target)?;
            fs::rename(temporary, target).map_err(|error| {
                CoreError::Io(format!("cannot publish {}: {error}", target.display()))
            })
        }
        Err(error) => Err(CoreError::Io(format!(
            "cannot publish {}: {error}",
            target.display()
        ))),
    }
}

/// Builds the FFmpeg `ffmetadata` file with book metadata and chapters.
pub(crate) fn ffmetadata(marks: &BookMarks) -> String {
    let mut text = String::from(";FFMETADATA1\n");
    text.push_str(&format!("title={}\n", escape_metadata(&marks.title)));
    if let Some(author) = &marks.author {
        text.push_str(&format!("artist={}\n", escape_metadata(author)));
    }
    text.push_str(&format!("language={}\n", escape_metadata(&marks.language)));
    for chapter in &marks.chapters {
        text.push_str("[CHAPTER]\n");
        text.push_str("TIMEBASE=1/1000\n");
        text.push_str(&format!("START={}\n", chapter.start_ms));
        text.push_str(&format!("END={}\n", chapter.end_ms));
        text.push_str(&format!("title={}\n", escape_metadata(&chapter.title)));
    }
    text
}

fn escape_metadata(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '\\' | '=' | ';' | '#' | '\n' => {
                escaped.push('\\');
                escaped.push(character);
            }
            '\r' => {}
            other => escaped.push(other),
        }
    }
    escaped
}

fn build_args(
    format: AudioFormat,
    input: &Path,
    metadata: &Path,
    cover: Option<&Path>,
    output: &Path,
) -> Vec<OsString> {
    let mut args: Vec<OsString> = vec![
        "-y".into(),
        "-loglevel".into(),
        "error".into(),
        "-i".into(),
        input.into(),
    ];
    if let Some(cover) = cover {
        args.push("-i".into());
        args.push(cover.into());
    }
    args.push("-i".into());
    args.push(metadata.into());
    let metadata_index: OsString = if cover.is_some() { "2" } else { "1" }.into();
    args.push("-map".into());
    args.push("0:a:0".into());
    if cover.is_some() {
        args.push("-map".into());
        args.push("1:v:0".into());
        args.push("-c:v".into());
        args.push("mjpeg".into());
        args.push("-disposition:v:0".into());
        args.push("attached_pic".into());
    }
    match format {
        AudioFormat::M4b => {
            args.push("-c:a".into());
            args.push("aac".into());
            args.push("-b:a".into());
            args.push(AUDIO_BITRATE.into());
            args.push("-ac".into());
            args.push("1".into());
            args.push("-movflags".into());
            args.push("+faststart".into());
            args.push("-map_metadata".into());
            args.push(metadata_index.clone());
            args.push("-map_chapters".into());
            args.push(metadata_index);
            args.push("-f".into());
            args.push("ipod".into());
        }
        AudioFormat::Mp3 => {
            args.push("-c:a".into());
            args.push("libmp3lame".into());
            args.push("-b:a".into());
            args.push(AUDIO_BITRATE.into());
            args.push("-ac".into());
            args.push("1".into());
            args.push("-id3v2_version".into());
            args.push("3".into());
            args.push("-map_metadata".into());
            args.push(metadata_index.clone());
            args.push("-map_chapters".into());
            args.push(metadata_index);
            args.push("-f".into());
            args.push("mp3".into());
        }
    }
    args.push(output.into());
    args
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurea_core::{BookMarks, ChapterMarks, MARKS_VERSION};

    fn sample_marks() -> BookMarks {
        BookMarks {
            version: MARKS_VERSION,
            book_id: "book-id".to_owned(),
            title: "El libro".to_owned(),
            author: Some("Ana = Autora; #1".to_owned()),
            language: "es".to_owned(),
            voice: "voice".to_owned(),
            duration_ms: 3_000,
            chapters: vec![
                ChapterMarks {
                    index: 0,
                    title: "Uno; con = signos # y \\ ruta".to_owned(),
                    start_ms: 0,
                    end_ms: 2_000,
                    sentences: Vec::new(),
                },
                ChapterMarks {
                    index: 1,
                    title: "Dos\nlínea".to_owned(),
                    start_ms: 2_000,
                    end_ms: 3_000,
                    sentences: Vec::new(),
                },
            ],
        }
    }

    #[test]
    fn writes_ffmetadata_with_metadata_chapters_and_escaping() {
        let marks = sample_marks();
        let metadata = ffmetadata(&marks);
        assert!(metadata.starts_with(";FFMETADATA1\ntitle=El libro\n"));
        assert!(metadata.contains("artist=Ana \\= Autora\\; \\#1\n"));
        assert!(metadata.contains("language=es\n"));
        assert_eq!(metadata.matches("[CHAPTER]\n").count(), 2);
        assert!(metadata.contains(
            "[CHAPTER]\nTIMEBASE=1/1000\nSTART=0\nEND=2000\ntitle=Uno\\; con \\= signos \\# y \\\\ ruta\n"
        ));
        assert!(metadata.contains("START=2000\nEND=3000\ntitle=Dos\\\nlínea\n"));

        let mut without_author = marks.clone();
        without_author.author = None;
        assert!(!ffmetadata(&without_author).contains("artist="));
    }

    #[test]
    fn parses_extends_and_labels_formats() {
        assert_eq!(AudioFormat::parse("M4B"), Some(AudioFormat::M4b));
        assert_eq!(AudioFormat::parse(".mp3"), Some(AudioFormat::Mp3));
        assert_eq!(AudioFormat::parse(" mp3 "), Some(AudioFormat::Mp3));
        assert_eq!(AudioFormat::parse("wav"), None);
        assert_eq!(AudioFormat::M4b.extension(), "m4b");
        assert_eq!(AudioFormat::Mp3.extension(), "mp3");
        assert_eq!(AudioFormat::M4b.label(), "M4B");
        assert_eq!(AudioFormat::Mp3.label(), "MP3");
    }
}

#[cfg(all(test, unix))]
mod ffmpeg_tests {
    use super::*;
    use std::ffi::OsStr;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::Mutex;

    use aurea_core::model::{Book, ImportedChapter};
    use aurea_core::{BookMarks, ChapterMarks, MARKS_VERSION};
    use aurea_store::Store;

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    struct EnvGuard {
        key: &'static str,
        previous: Option<OsString>,
    }

    impl EnvGuard {
        fn set(key: &'static str, value: &OsStr) -> Self {
            let previous = std::env::var_os(key);
            std::env::set_var(key, value);
            Self { key, previous }
        }
    }

    impl Drop for EnvGuard {
        fn drop(&mut self) {
            match &self.previous {
                Some(value) => std::env::set_var(self.key, value),
                None => std::env::remove_var(self.key),
            }
        }
    }

    fn shell_quote(value: &Path) -> String {
        format!("'{}'", value.display().to_string().replace('\'', "'\\''"))
    }

    fn fake_ffmpeg(directory: &Path) -> (PathBuf, PathBuf, PathBuf) {
        let script = directory.join("fake-ffmpeg.sh");
        let log = directory.join("ffmpeg-args.log");
        let captured = directory.join("captured.ffmeta");
        let body = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > {}\nfor arg in \"$@\"; do\n  case \"$arg\" in\n    *.ffmeta) cat \"$arg\" > {} ;;\n  esac\ndone\nfor arg in \"$@\"; do last=\"$arg\"; done\nprintf 'fake-audio-data' > \"$last\"\n",
            shell_quote(&log),
            shell_quote(&captured),
        );
        fs::write(&script, body).unwrap();
        let mut permissions = fs::metadata(&script).unwrap().permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&script, permissions).unwrap();
        (script, log, captured)
    }

    fn converted_bundle(root: &Path, title: &str, cover: bool) -> (Store, Id) {
        let bundle = root.join(aurea_core::text::slugify(title));
        fs::create_dir_all(&bundle).unwrap();
        fs::write(bundle.join("book.opus"), b"opus").unwrap();
        let mut store = Store::open_in_memory().unwrap();
        let book = Book {
            id: Id::new(),
            title: title.to_owned(),
            author: None,
            language: Some("es".to_owned()),
            cover_path: None,
            source_path: PathBuf::from("/tmp/x.epub"),
            source_hash: "hash".to_owned(),
            created_at: "2026-01-01T00:00:00Z".to_owned(),
            updated_at: "2026-01-01T00:00:00Z".to_owned(),
        };
        store
            .insert_book(
                &book,
                &[ImportedChapter {
                    title: "Uno".to_owned(),
                    paragraphs: vec!["Hola.".to_owned()],
                }],
                "es",
            )
            .unwrap();
        let marks = BookMarks {
            version: MARKS_VERSION,
            book_id: book.id.to_string(),
            title: title.to_owned(),
            author: Some("Ana = Autora".to_owned()),
            language: "es".to_owned(),
            voice: "voice".to_owned(),
            duration_ms: 2_000,
            chapters: vec![ChapterMarks {
                index: 0,
                title: "Uno; con = signos # y \\ ruta".to_owned(),
                start_ms: 0,
                end_ms: 2_000,
                sentences: Vec::new(),
            }],
        };
        fs::write(
            bundle.join("book.marks.json"),
            serde_json::to_vec(&marks).unwrap(),
        )
        .unwrap();
        if cover {
            fs::write(bundle.join("cover.jpg"), b"cover").unwrap();
        }
        (store, book.id)
    }

    fn has_pair(args: &[String], flag: &str, value: &str) -> bool {
        args.windows(2)
            .any(|pair| pair[0] == flag && pair[1] == value)
    }

    #[test]
    fn exports_m4b_with_cover_chapters_and_ffmetadata() {
        let _lock = ENV_LOCK.lock().unwrap_or_else(|error| error.into_inner());
        let directory = tempfile::tempdir().unwrap();
        let output_root = directory.path().join("out");
        let (store, book_id) = converted_bundle(&output_root, "El libro", true);
        let (script, log, captured) = fake_ffmpeg(directory.path());
        let _ffmpeg = EnvGuard::set("AUREA_FFMPEG", script.as_os_str());

        let destination = directory.path().join("export");
        let summary = export_audiobook(
            &store,
            &output_root,
            &book_id,
            &destination,
            AudioFormat::M4b,
            false,
        )
        .unwrap();

        assert_eq!(summary.path, destination.join("el-libro.m4b"));
        assert_eq!(summary.format, AudioFormat::M4b);
        assert_eq!(summary.bytes, "fake-audio-data".len() as u64);
        assert_eq!(summary.chapters, 1);
        assert!(summary.path.is_file());
        assert_eq!(fs::read(&summary.path).unwrap(), b"fake-audio-data");

        let args: Vec<String> = fs::read_to_string(&log)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        assert!(has_pair(&args, "-c:a", "aac"));
        assert!(has_pair(&args, "-movflags", "+faststart"));
        assert!(has_pair(&args, "-map", "1:v:0"));
        assert!(has_pair(&args, "-c:v", "mjpeg"));
        assert!(has_pair(&args, "-disposition:v:0", "attached_pic"));
        assert!(has_pair(&args, "-map_metadata", "2"));
        assert!(has_pair(&args, "-map_chapters", "2"));
        assert!(has_pair(&args, "-f", "ipod"));
        assert!(args.iter().any(|arg| arg.ends_with("cover.jpg")));
        assert!(args.iter().any(|arg| arg.ends_with(".ffmeta")));
        let temporary = args.last().unwrap();
        assert!(temporary.ends_with(".tmp"));
        assert!(!Path::new(temporary).exists());

        let metadata = fs::read_to_string(&captured).unwrap();
        assert!(metadata.starts_with(";FFMETADATA1\n"));
        assert!(metadata.contains("title=El libro\n"));
        assert!(metadata.contains("artist=Ana \\= Autora\n"));
        assert!(metadata.contains("[CHAPTER]\nTIMEBASE=1/1000\nSTART=0\nEND=2000\n"));
        assert!(metadata.contains("title=Uno\\; con \\= signos \\# y \\\\ ruta\n"));

        let error = export_audiobook(
            &store,
            &output_root,
            &book_id,
            &destination,
            AudioFormat::M4b,
            false,
        )
        .unwrap_err();
        assert!(matches!(error, CoreError::Duplicate(_)));
        export_audiobook(
            &store,
            &output_root,
            &book_id,
            &destination,
            AudioFormat::M4b,
            true,
        )
        .unwrap();
    }

    #[test]
    fn exports_mp3_without_cover() {
        let _lock = ENV_LOCK.lock().unwrap_or_else(|error| error.into_inner());
        let directory = tempfile::tempdir().unwrap();
        let output_root = directory.path().join("out");
        let (store, book_id) = converted_bundle(&output_root, "El libro", false);
        let (script, log, _captured) = fake_ffmpeg(directory.path());
        let _ffmpeg = EnvGuard::set("AUREA_FFMPEG", script.as_os_str());

        let destination = directory.path().join("export");
        let summary = export_audiobook(
            &store,
            &output_root,
            &book_id,
            &destination,
            AudioFormat::Mp3,
            false,
        )
        .unwrap();

        assert_eq!(summary.path, destination.join("el-libro.mp3"));
        assert_eq!(summary.format, AudioFormat::Mp3);

        let args: Vec<String> = fs::read_to_string(&log)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        assert!(has_pair(&args, "-c:a", "libmp3lame"));
        assert!(has_pair(&args, "-id3v2_version", "3"));
        assert!(has_pair(&args, "-map_metadata", "1"));
        assert!(has_pair(&args, "-map_chapters", "1"));
        assert!(has_pair(&args, "-f", "mp3"));
        assert!(!args.iter().any(|arg| arg.contains("attached_pic")));
        assert!(!args.iter().any(|arg| arg.ends_with("cover.jpg")));
        assert_eq!(args.iter().filter(|arg| *arg == "-i").count(), 2);
    }

    #[test]
    fn cleans_up_when_ffmpeg_fails() {
        let _lock = ENV_LOCK.lock().unwrap_or_else(|error| error.into_inner());
        let directory = tempfile::tempdir().unwrap();
        let output_root = directory.path().join("out");
        let (store, book_id) = converted_bundle(&output_root, "El libro", true);
        let script = directory.path().join("failing-ffmpeg.sh");
        fs::write(&script, "#!/bin/sh\necho 'boom' >&2\nexit 1\n").unwrap();
        let mut permissions = fs::metadata(&script).unwrap().permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&script, permissions).unwrap();
        let _ffmpeg = EnvGuard::set("AUREA_FFMPEG", script.as_os_str());

        let destination = directory.path().join("export");
        let error = export_audiobook(
            &store,
            &output_root,
            &book_id,
            &destination,
            AudioFormat::M4b,
            false,
        )
        .unwrap_err();
        assert!(matches!(error, CoreError::Audio(_)));
        let leftovers: Vec<_> = fs::read_dir(&destination)
            .unwrap()
            .filter_map(Result::ok)
            .map(|entry| entry.file_name())
            .collect();
        assert!(leftovers.is_empty(), "temporary files left: {leftovers:?}");
    }
}
