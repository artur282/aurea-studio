use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

struct Fixture;

impl Fixture {
    fn write(directory: &Path) -> PathBuf {
        Self::write_named(directory, "el-libro.epub", "El libro", "Primera frase.")
    }

    fn write_named(
        directory: &Path,
        file_name: &str,
        title: &str,
        first_sentence: &str,
    ) -> PathBuf {
        let path = directory.join(file_name);
        let file = std::fs::File::create(&path).unwrap();
        let mut writer = ZipWriter::new(file);
        let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        writer.start_file("mimetype", stored).unwrap();
        writer.write_all(b"application/epub+zip").unwrap();
        writer
            .start_file("META-INF/container.xml", deflated)
            .unwrap();
        writer
            .write_all(
                br#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#,
            )
            .unwrap();
        writer.start_file("OEBPS/content.opf", deflated).unwrap();
        let opf = format!(
            r#"<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
<dc:title>{title}</dc:title><dc:creator>Ana Perez</dc:creator><dc:language>es</dc:language>
<meta name="cover" content="cover-img"/>
</metadata>
<manifest>
<item id="c1" href="text/ch1.xhtml" media-type="application/xhtml+xml"/>
<item id="c2" href="text/ch2.xhtml" media-type="application/xhtml+xml"/>
<item id="cover-img" href="images/cover.jpg" media-type="image/jpeg"/>
</manifest>
<spine><itemref idref="c1"/><itemref idref="c2"/></spine>
</package>"#
        );
        writer.write_all(opf.as_bytes()).unwrap();
        writer.start_file("OEBPS/text/ch1.xhtml", deflated).unwrap();
        let first = format!(
            r#"<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Uno</title></head><body><h1>Uno</h1><p>{first_sentence}</p><p>Segunda frase.</p></body></html>"#
        );
        writer.write_all(first.as_bytes()).unwrap();
        writer.start_file("OEBPS/text/ch2.xhtml", deflated).unwrap();
        writer
            .write_all(
                br#"<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Dos</title></head><body><h1>Dos</h1><p>Tercera frase.</p></body></html>"#,
            )
            .unwrap();
        writer
            .start_file("OEBPS/images/cover.jpg", deflated)
            .unwrap();
        writer.write_all(b"\xFF\xD8\xFF\xE0cover").unwrap();
        writer.finish().unwrap();
        path
    }
}

fn fake_tools(directory: &Path) -> PathBuf {
    let bin = directory.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let piper = bin.join("piper");
    std::fs::write(
        &piper,
        r#"#!/usr/bin/env bash
if [ "$1" = "--version" ]; then echo "piper 1.2.3"; exit 0; fi
printf '%s\n' "$*" >> "$(dirname "$0")/piper.log"
out=""
while [ $# -gt 0 ]; do
  case "$1" in
    --output_file) out="$2"; shift 2 ;;
    *) shift ;;
  esac
done
printf 'RIFF\x98\x22\x00\x00WAVEfmt \x10\x00\x00\x00\x01\x00\x01\x00\x22\x56\x00\x00\x44\xac\x00\x00\x02\x00\x10\x00data\x74\x22\x00\x00' > "$out"
head -c 8820 /dev/zero >> "$out"
"#,
    )
    .unwrap();
    let ffmpeg = bin.join("ffmpeg");
    std::fs::write(
        &ffmpeg,
        r#"#!/usr/bin/env bash
if [ "$1" = "--version" ]; then echo "ffmpeg version 7.0"; exit 0; fi
out=""
for arg in "$@"; do
  if [ "$arg" = "pipe:1" ]; then
    head -c 3200 /dev/zero
    printf '\x00\x00\x80\x3f'
    head -c 3200 /dev/zero
    printf '\x00\x00\x80\x3f'
    exit 0
  fi
  out="$arg"
done
printf 'fake-opus' > "$out"
"#,
    )
    .unwrap();
    for tool in [&piper, &ffmpeg] {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(tool, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    bin
}

fn make_voice(root: &Path) -> PathBuf {
    let voice = root.join("voices-src/es_ES-sharvard-medium");
    std::fs::create_dir_all(&voice).unwrap();
    std::fs::write(voice.join("voice.onnx"), b"onnx").unwrap();
    std::fs::write(
        voice.join("voice.onnx.json"),
        r#"{"audio":{"sample_rate":22050}}"#,
    )
    .unwrap();
    voice
}

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

fn cli(data_dir: &Path, bin: &Path, args: &[&str]) -> Run {
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let output = Command::new(env!("CARGO_BIN_EXE_aurea-studio"))
        .arg("--data-dir")
        .arg(data_dir)
        .args(args)
        .env("PATH", path)
        .env_remove("AUREA_STUDIO_HOME")
        .output()
        .unwrap();
    Run {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn json_of(text: &str) -> serde_json::Value {
    serde_json::from_str(text.trim())
        .unwrap_or_else(|error| panic!("invalid JSON: {error}: {text}"))
}

#[test]
fn removes_an_installed_voice_from_the_cli() {
    let directory = tempfile::tempdir().unwrap();
    let data_dir = directory.path().join("data");
    let bin = fake_tools(directory.path());
    let voice = make_voice(directory.path());

    let installed = cli(
        &data_dir,
        &bin,
        &["voices", "install", voice.to_str().unwrap(), "--json"],
    );
    assert_eq!(installed.code, 0, "stderr: {}", installed.stderr);

    let removed = cli(
        &data_dir,
        &bin,
        &["voices", "remove", "es_ES-sharvard-medium", "--json"],
    );
    assert_eq!(removed.code, 0, "stderr: {}", removed.stderr);
    assert_eq!(json_of(&removed.stdout)["status"], "removed");

    let listed = cli(&data_dir, &bin, &["voices", "list", "--json"]);
    assert_eq!(listed.code, 0, "stderr: {}", listed.stderr);
    assert_eq!(json_of(&listed.stdout).as_array().unwrap().len(), 0);
    assert!(!data_dir.join("voices/es_ES-sharvard-medium").exists());

    let missing = cli(
        &data_dir,
        &bin,
        &["voices", "remove", "es_ES-sharvard-medium"],
    );
    assert_ne!(missing.code, 0);
    assert!(
        missing.stderr.contains("not found"),
        "stderr: {}",
        missing.stderr
    );
}

#[test]
fn edits_reuse_unchanged_chapters_when_reconverting() {
    let directory = tempfile::tempdir().unwrap();
    let data_dir = directory.path().join("data");
    let bin = fake_tools(directory.path());
    let voice = make_voice(directory.path());
    let epub = Fixture::write(directory.path());

    let imported = cli(
        &data_dir,
        &bin,
        &["import", epub.to_str().unwrap(), "--json"],
    );
    assert_eq!(imported.code, 0, "stderr: {}", imported.stderr);
    let book_id = json_of(&imported.stdout)["book_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let installed = cli(
        &data_dir,
        &bin,
        &["voices", "install", voice.to_str().unwrap(), "--json"],
    );
    assert_eq!(installed.code, 0, "stderr: {}", installed.stderr);

    let first = cli(
        &data_dir,
        &bin,
        &[
            "convert",
            &book_id,
            "--voice",
            "es_ES-sharvard-medium",
            "--json",
        ],
    );
    assert_eq!(first.code, 0, "stderr: {}", first.stderr);
    let log = bin.join("piper.log");
    let initial = std::fs::read_to_string(&log).unwrap().lines().count();
    assert_eq!(initial, 5, "the fixture has five sentences");

    {
        let connection = rusqlite::Connection::open(data_dir.join("library.db")).unwrap();
        connection
            .execute(
                "UPDATE sentences SET original_text = text, text = 'Frase editada.', char_count = 13
                 WHERE id = (SELECT s.id FROM sentences s JOIN chapters c ON c.id = s.chapter_id
                             WHERE c.book_id = ?1 AND s.text = 'Primera frase.')",
                rusqlite::params![book_id],
            )
            .unwrap();
    }

    let second = cli(
        &data_dir,
        &bin,
        &[
            "convert",
            &book_id,
            "--voice",
            "es_ES-sharvard-medium",
            "--force",
            "--json",
        ],
    );
    assert_eq!(second.code, 0, "stderr: {}", second.stderr);
    assert!(second.stdout.contains("\"status\":\"completed\""));
    let after = std::fs::read_to_string(&log).unwrap().lines().count();
    assert_eq!(
        after - initial,
        3,
        "only the edited chapter (three sentences) should be re-synthesized"
    );

    let output = json_of(&second.stdout)["output_dir"]
        .as_str()
        .unwrap()
        .to_owned();
    let marks =
        json_of(&std::fs::read_to_string(Path::new(&output).join("book.marks.json")).unwrap());
    assert!(marks["chapters"][0]["sentences"]
        .as_array()
        .unwrap()
        .iter()
        .any(|sentence| sentence["text"] == "Frase editada."));
    assert!(marks["chapters"][1]["sentences"]
        .as_array()
        .unwrap()
        .iter()
        .any(|sentence| sentence["text"] == "Tercera frase."));
}

#[test]
fn batch_converts_every_book_and_skips_existing_bundles() {
    let directory = tempfile::tempdir().unwrap();
    let data_dir = directory.path().join("data");
    let bin = fake_tools(directory.path());
    let voice = make_voice(directory.path());
    let first = Fixture::write_named(directory.path(), "uno.epub", "Libro uno", "Frase uno.");
    let second = Fixture::write_named(directory.path(), "dos.epub", "Libro dos", "Frase dos.");

    for path in [&first, &second] {
        let imported = cli(
            &data_dir,
            &bin,
            &["import", path.to_str().unwrap(), "--json"],
        );
        assert_eq!(imported.code, 0, "stderr: {}", imported.stderr);
    }
    let installed = cli(
        &data_dir,
        &bin,
        &["voices", "install", voice.to_str().unwrap(), "--json"],
    );
    assert_eq!(installed.code, 0, "stderr: {}", installed.stderr);

    let out = directory.path().join("batch-out");
    let batch = cli(
        &data_dir,
        &bin,
        &[
            "batch",
            "--voice",
            "es_ES-sharvard-medium",
            "--out",
            out.to_str().unwrap(),
            "--json",
        ],
    );
    assert_eq!(batch.code, 0, "stderr: {}", batch.stderr);
    let lines: Vec<serde_json::Value> = batch
        .stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(json_of)
        .collect();
    assert_eq!(lines.len(), 3, "stdout: {}", batch.stdout);
    assert_eq!(lines[0]["status"], "completed");
    assert_eq!(lines[1]["status"], "completed");
    assert_eq!(lines[2]["status"], "batch_completed");
    assert_eq!(lines[2]["total"], 2);
    assert_eq!(lines[2]["completed"], 2);
    assert_eq!(lines[2]["failed"], 0);
    for slug in ["libro-uno", "libro-dos"] {
        assert!(out.join(slug).join("book.opus").is_file());
        assert!(out.join(slug).join("book.marks.json").is_file());
    }

    let again = cli(
        &data_dir,
        &bin,
        &[
            "batch",
            "--voice",
            "es_ES-sharvard-medium",
            "--out",
            out.to_str().unwrap(),
            "--json",
        ],
    );
    assert_eq!(again.code, 0, "stderr: {}", again.stderr);
    let lines: Vec<serde_json::Value> = again
        .stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(json_of)
        .collect();
    assert_eq!(lines[0]["status"], "skipped");
    assert_eq!(lines[1]["status"], "skipped");
    assert_eq!(lines[2]["skipped"], 2);
}

#[test]
fn import_convert_resume_and_delete() {
    let directory = tempfile::tempdir().unwrap();
    let data_dir = directory.path().join("data");
    let bin = fake_tools(directory.path());
    let voice = make_voice(directory.path());
    let epub = Fixture::write(directory.path());

    // The command surface stays discoverable.
    let help = cli(&data_dir, &bin, &["--help"]);
    assert_eq!(help.code, 0, "stderr: {}", help.stderr);
    assert!(help.stdout.contains("convert"));
    assert!(help.stdout.contains("mcp"));

    // Import.
    let imported = cli(
        &data_dir,
        &bin,
        &["import", epub.to_str().unwrap(), "--json"],
    );
    assert_eq!(imported.code, 0, "stderr: {}", imported.stderr);
    let imported = json_of(&imported.stdout);
    assert_eq!(imported["status"], "imported");
    assert_eq!(imported["chapters"], 2);
    assert_eq!(imported["sentences"], 5);
    let book_id = imported["book_id"].as_str().unwrap().to_owned();

    // Re-importing the same file is a no-op.
    let duplicate = cli(
        &data_dir,
        &bin,
        &["import", epub.to_str().unwrap(), "--json"],
    );
    assert_eq!(duplicate.code, 0);
    assert_eq!(json_of(&duplicate.stdout)["status"], "duplicate");

    let listed = cli(&data_dir, &bin, &["library", "list", "--json"]);
    assert_eq!(listed.code, 0);
    assert_eq!(json_of(&listed.stdout).as_array().unwrap().len(), 1);

    // Converting without a voice fails with the dependency exit code.
    let no_voice = cli(&data_dir, &bin, &["convert", &book_id, "--json"]);
    assert_eq!(no_voice.code, 5, "stderr: {}", no_voice.stderr);

    // Install the local voice.
    let installed = cli(
        &data_dir,
        &bin,
        &["voices", "install", voice.to_str().unwrap(), "--json"],
    );
    assert_eq!(installed.code, 0, "stderr: {}", installed.stderr);
    assert_eq!(json_of(&installed.stdout)["id"], "es_ES-sharvard-medium");
    let voices = cli(&data_dir, &bin, &["voices", "list", "--json"]);
    assert_eq!(json_of(&voices.stdout).as_array().unwrap().len(), 1);

    // Convert with --keep-temp so the chapter cache survives for the resume test.
    let converted = cli(
        &data_dir,
        &bin,
        &[
            "convert",
            &book_id,
            "--voice",
            "es_ES-sharvard-medium",
            "--keep-temp",
            "--json",
        ],
    );
    assert_eq!(converted.code, 0, "stderr: {}", converted.stderr);
    let summary = json_of(&converted.stdout);
    assert_eq!(summary["status"], "completed");
    assert_eq!(summary["chapters"], 2);
    assert_eq!(summary["duration_ms"], 1000);
    let output_dir = PathBuf::from(summary["output_dir"].as_str().unwrap());
    assert!(output_dir.join("book.opus").is_file());
    assert!(output_dir.join("book.marks.json").is_file());
    assert!(output_dir.join("metadata.json").is_file());
    assert!(output_dir.join("cover.jpg").is_file());
    let marks = json_of(&std::fs::read_to_string(output_dir.join("book.marks.json")).unwrap());
    assert_eq!(marks["version"], 1);
    assert_eq!(marks["duration_ms"], 1000);
    assert_eq!(marks["chapters"][1]["start_ms"], 600);
    assert_eq!(marks["chapters"][0]["sentences"][0]["end_ms"], 200);
    assert_eq!(marks["chapters"][0]["sentences"][0]["text"], "Uno");
    let metadata = json_of(&std::fs::read_to_string(output_dir.join("metadata.json")).unwrap());
    assert_eq!(metadata["voice"], "es_ES-sharvard-medium");
    assert_eq!(metadata["chapters"], 2);

    // The waveform is generated from the final Opus and cached beside it.
    let waveform = cli(&data_dir, &bin, &["waveform", &book_id, "--json"]);
    assert_eq!(waveform.code, 0, "stderr: {}", waveform.stderr);
    let waveform = json_of(&waveform.stdout);
    assert_eq!(waveform["duration_ms"], 200);
    assert_eq!(waveform["buckets"], 600);
    assert!(waveform["peaks"]
        .as_array()
        .unwrap()
        .iter()
        .any(|peak| peak == 255));
    assert!(output_dir.join("book.waveform.json").is_file());

    // A second conversion without --force refuses to overwrite.
    let refused = cli(&data_dir, &bin, &["convert", &book_id, "--json"]);
    assert_eq!(refused.code, 2, "stderr: {}", refused.stderr);
    assert!(refused.stderr.contains("--force"));

    // Simulate a crash: pause the job and forget the second chapter.
    let job_id = summary["job_id"].as_str().unwrap().to_owned();
    {
        let connection = rusqlite::Connection::open(data_dir.join("library.db")).unwrap();
        connection
            .execute(
                "DELETE FROM job_chapters WHERE job_id = ?1 AND chapter_id NOT IN \
                 (SELECT id FROM chapters WHERE book_id = ?2 AND \"index\" = 0)",
                rusqlite::params![job_id, book_id],
            )
            .unwrap();
        connection
            .execute(
                "UPDATE jobs SET status = 'paused' WHERE id = ?1",
                rusqlite::params![job_id],
            )
            .unwrap();
    }
    let resumed = cli(
        &data_dir,
        &bin,
        &[
            "convert",
            &book_id,
            "--voice",
            "es_ES-sharvard-medium",
            "--keep-temp",
        ],
    );
    assert_eq!(resumed.code, 0, "stderr: {}", resumed.stderr);
    assert!(
        resumed.stdout.contains("(reused)"),
        "stdout: {}",
        resumed.stdout
    );
    let marks = json_of(&std::fs::read_to_string(output_dir.join("book.marks.json")).unwrap());
    assert_eq!(
        marks["duration_ms"], 1000,
        "resume must not duplicate audio"
    );

    let jobs = cli(&data_dir, &bin, &["jobs", "list", "--json"]);
    assert_eq!(jobs.code, 0);
    let jobs = json_of(&jobs.stdout);
    assert_eq!(jobs.as_array().unwrap().len(), 1);
    assert_eq!(jobs[0]["status"], "completed");

    // Deletion requires --yes.
    let export_dir = data_dir.join("usb-export");
    let exported = cli(
        &data_dir,
        &bin,
        &[
            "export",
            &book_id,
            "--to",
            export_dir.to_str().unwrap(),
            "--zip",
            "--json",
        ],
    );
    assert_eq!(exported.code, 0, "stderr: {}", exported.stderr);
    let summary = json_of(&exported.stdout);
    let folder = summary["folder"].as_str().unwrap();
    assert!(Path::new(folder).join("book.opus").is_file());
    assert!(Path::new(folder).join("book.marks.json").is_file());
    let zip = summary["zip"].as_str().unwrap();
    assert!(Path::new(zip).is_file());

    // Android sidecars use camelCase, chapter-relative times and UTF-16 offsets.
    let android_dir = data_dir.join("android-export");
    let android = cli(
        &data_dir,
        &bin,
        &[
            "export",
            &book_id,
            "--to",
            android_dir.to_str().unwrap(),
            "--android-sidecars",
            "--zip",
            "--json",
        ],
    );
    assert_eq!(android.code, 0, "stderr: {}", android.stderr);
    let android_summary = json_of(&android.stdout);
    assert_eq!(android_summary["android_sidecars"], 2);
    let android_zip = android_summary["zip"].as_str().unwrap();
    let mut zip = zip::ZipArchive::new(std::fs::File::open(android_zip).unwrap()).unwrap();
    assert!(zip.by_name("android/chapter_00000.json").is_ok());
    assert!(zip.by_name("android/audio/chapter_00000.opus").is_ok());
    assert!(android_dir
        .join("el-libro/android/audio/chapter_00001.opus")
        .is_file());
    let sidecar_path = android_dir
        .join("el-libro")
        .join("android")
        .join("chapter_00000.json");
    let sidecar = json_of(&std::fs::read_to_string(&sidecar_path).unwrap());
    assert_eq!(sidecar["chapter"], 0);
    assert_eq!(sidecar["voice"], "es_ES-sharvard-medium");
    assert_eq!(sidecar["utterances"][0]["i"], 0);
    assert_eq!(sidecar["utterances"][0]["para"], 0);
    assert_eq!(sidecar["utterances"][0]["startMs"], 0);
    assert_eq!(sidecar["utterances"][0]["text"], "Uno");
    let first = &sidecar["utterances"][0];
    assert_eq!(
        first["charEnd"].as_u64().unwrap() - first["charStart"].as_u64().unwrap(),
        first["text"].as_str().unwrap().encode_utf16().count() as u64
    );
    let second_chapter = json_of(
        &std::fs::read_to_string(android_dir.join("el-libro/android/chapter_00001.json")).unwrap(),
    );
    assert_eq!(second_chapter["utterances"][0]["startMs"], 0);

    let refused = cli(&data_dir, &bin, &["library", "delete", &book_id]);
    assert_eq!(refused.code, 2);
    let deleted = cli(&data_dir, &bin, &["library", "delete", &book_id, "--yes"]);
    assert_eq!(deleted.code, 0, "stderr: {}", deleted.stderr);
    let listed = cli(&data_dir, &bin, &["library", "list", "--json"]);
    assert!(json_of(&listed.stdout).as_array().unwrap().is_empty());
    assert!(!data_dir.join("library").join(&book_id).exists());
}

fn make_voice_named(root: &Path, id: &str) -> PathBuf {
    let voice = root.join(format!("voices-src/{id}"));
    std::fs::create_dir_all(&voice).unwrap();
    std::fs::write(voice.join("voice.onnx"), b"onnx").unwrap();
    std::fs::write(
        voice.join("voice.onnx.json"),
        r#"{"audio":{"sample_rate":22050}}"#,
    )
    .unwrap();
    voice
}

#[test]
fn casting_and_pronunciations_select_voices_and_invalidate_cache() {
    let directory = tempfile::tempdir().unwrap();
    let data_dir = directory.path().join("data");
    let bin = fake_tools(directory.path());
    let first = make_voice_named(directory.path(), "es_ES-sharvard-medium");
    let second = make_voice_named(directory.path(), "es_MX-carlfm-x_low");
    let epub = Fixture::write_named(
        directory.path(),
        "dialogo.epub",
        "Diálogo",
        "\"Hola mundo.\"",
    );
    let imported = cli(
        &data_dir,
        &bin,
        &["import", epub.to_str().unwrap(), "--json"],
    );
    assert_eq!(imported.code, 0, "stderr: {}", imported.stderr);
    let book_id = json_of(&imported.stdout)["book_id"]
        .as_str()
        .unwrap()
        .to_owned();
    for voice in [&first, &second] {
        let installed = cli(
            &data_dir,
            &bin,
            &["voices", "install", voice.to_str().unwrap(), "--json"],
        );
        assert_eq!(installed.code, 0, "stderr: {}", installed.stderr);
    }

    let dialogue = cli(
        &data_dir,
        &bin,
        &["cast", "dialogue", &book_id, "es_MX-carlfm-x_low", "--json"],
    );
    assert_eq!(dialogue.code, 0, "stderr: {}", dialogue.stderr);
    let chapter = cli(
        &data_dir,
        &bin,
        &[
            "cast",
            "chapter",
            &book_id,
            "1",
            "es_ES-sharvard-medium",
            "--json",
        ],
    );
    assert_eq!(chapter.code, 0, "stderr: {}", chapter.stderr);
    let sentence = cli(
        &data_dir,
        &bin,
        &["cast", "sentence", &book_id, "0", "2", "none", "--json"],
    );
    assert_eq!(sentence.code, 0, "stderr: {}", sentence.stderr);
    let shown = cli(&data_dir, &bin, &["cast", "show", &book_id, "--json"]);
    assert_eq!(shown.code, 0, "stderr: {}", shown.stderr);
    let shown = json_of(&shown.stdout);
    assert_eq!(shown["dialogue_voice"], "es_MX-carlfm-x_low");
    assert_eq!(shown["chapters"][1]["voice"], "es_ES-sharvard-medium");

    let first_convert = cli(
        &data_dir,
        &bin,
        &[
            "convert",
            &book_id,
            "--voice",
            "es_ES-sharvard-medium",
            "--json",
        ],
    );
    assert_eq!(first_convert.code, 0, "stderr: {}", first_convert.stderr);
    let log_path = bin.join("piper.log");
    let lines = std::fs::read_to_string(&log_path).unwrap();
    let dialogue_lines = lines
        .lines()
        .filter(|line| line.contains("es_MX-carlfm-x_low"))
        .count();
    assert_eq!(
        dialogue_lines, 1,
        "the quoted sentence uses the dialogue voice: {lines}"
    );

    let initial = lines.lines().count();
    let pronounce = cli(
        &data_dir,
        &bin,
        &["pronounce", "set", &book_id, "Tercera", "Tersera", "--json"],
    );
    assert_eq!(pronounce.code, 0, "stderr: {}", pronounce.stderr);
    let listed = cli(&data_dir, &bin, &["pronounce", "list", &book_id, "--json"]);
    assert_eq!(listed.code, 0, "stderr: {}", listed.stderr);
    assert_eq!(json_of(&listed.stdout)[0]["pattern"], "Tercera");

    let second_convert = cli(
        &data_dir,
        &bin,
        &[
            "convert",
            &book_id,
            "--voice",
            "es_ES-sharvard-medium",
            "--force",
            "--json",
        ],
    );
    assert_eq!(second_convert.code, 0, "stderr: {}", second_convert.stderr);
    let after = std::fs::read_to_string(&log_path).unwrap().lines().count();
    assert_eq!(
        after - initial,
        2,
        "only the chapter containing the pronounced word is re-synthesized"
    );
    let removed = cli(
        &data_dir,
        &bin,
        &["pronounce", "remove", &book_id, "Tercera"],
    );
    assert_eq!(removed.code, 0, "stderr: {}", removed.stderr);
    let listed = cli(&data_dir, &bin, &["pronounce", "list", &book_id, "--json"]);
    assert_eq!(json_of(&listed.stdout).as_array().unwrap().len(), 0);
}

#[test]
fn chapters_reorder_merge_split_and_show_diff() {
    let directory = tempfile::tempdir().unwrap();
    let data_dir = directory.path().join("data");
    let bin = fake_tools(directory.path());
    let epub = Fixture::write(directory.path());
    let imported = cli(
        &data_dir,
        &bin,
        &["import", epub.to_str().unwrap(), "--json"],
    );
    let book_id = json_of(&imported.stdout)["book_id"]
        .as_str()
        .unwrap()
        .to_owned();
    {
        let connection = rusqlite::Connection::open(data_dir.join("library.db")).unwrap();
        connection
            .execute(
                "UPDATE chapters SET original_title = title, title = 'Renombrado' WHERE book_id = ?1 AND \"index\" = 0",
                rusqlite::params![book_id],
            )
            .unwrap();
    }

    let initial = cli(&data_dir, &bin, &["chapters", "show", &book_id, "--json"]);
    assert_eq!(initial.code, 0, "stderr: {}", initial.stderr);
    let initial = json_of(&initial.stdout);
    assert_eq!(initial["chapters"][0]["changes"]["title_original"], "Uno");
    assert_eq!(initial["chapters"][0]["title"], "Renombrado");
    assert_eq!(initial["chapters"][0]["sentences"], 3);

    let split = cli(
        &data_dir,
        &bin,
        &[
            "chapters", "split", &book_id, "0", "--at", "2", "--title", "Mitad",
        ],
    );
    assert_eq!(split.code, 0, "stderr: {}", split.stderr);
    let after_split = cli(&data_dir, &bin, &["chapters", "show", &book_id, "--json"]);
    let after_split = json_of(&after_split.stdout);
    assert_eq!(after_split["chapters"].as_array().unwrap().len(), 3);
    assert_eq!(after_split["chapters"][1]["title"], "Mitad");
    assert_eq!(after_split["chapters"][0]["sentences"], 1);
    assert_eq!(after_split["chapters"][1]["sentences"], 2);

    let merge = cli(&data_dir, &bin, &["chapters", "merge", &book_id, "0"]);
    assert_eq!(merge.code, 0, "stderr: {}", merge.stderr);
    let after_merge = cli(&data_dir, &bin, &["chapters", "show", &book_id, "--json"]);
    let after_merge = json_of(&after_merge.stdout);
    assert_eq!(after_merge["chapters"].as_array().unwrap().len(), 2);
    assert_eq!(after_merge["chapters"][0]["sentences"], 3);

    let moved = cli(
        &data_dir,
        &bin,
        &["chapters", "move", &book_id, "0", "--direction", "down"],
    );
    assert_eq!(moved.code, 0, "stderr: {}", moved.stderr);
    let after_move = cli(&data_dir, &bin, &["chapters", "show", &book_id, "--json"]);
    let after_move = json_of(&after_move.stdout);
    assert_eq!(after_move["chapters"][0]["title"], "Dos");
    assert_eq!(after_move["chapters"][1]["title"], "Renombrado");
    let again = cli(
        &data_dir,
        &bin,
        &["chapters", "move", &book_id, "1", "--direction", "down"],
    );
    assert_ne!(again.code, 0);
}

#[test]
fn reordering_chapters_reuses_cached_audio_with_new_indexes() {
    let directory = tempfile::tempdir().unwrap();
    let data_dir = directory.path().join("data");
    let bin = fake_tools(directory.path());
    let voice = make_voice(directory.path());
    let epub = Fixture::write(directory.path());
    let imported = cli(
        &data_dir,
        &bin,
        &["import", epub.to_str().unwrap(), "--json"],
    );
    let book_id = json_of(&imported.stdout)["book_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let installed = cli(
        &data_dir,
        &bin,
        &["voices", "install", voice.to_str().unwrap(), "--json"],
    );
    assert_eq!(installed.code, 0, "stderr: {}", installed.stderr);
    let first = cli(
        &data_dir,
        &bin,
        &[
            "convert",
            &book_id,
            "--voice",
            "es_ES-sharvard-medium",
            "--json",
        ],
    );
    assert_eq!(first.code, 0, "stderr: {}", first.stderr);
    let log_path = bin.join("piper.log");
    let initial = std::fs::read_to_string(&log_path).unwrap().lines().count();

    let moved = cli(
        &data_dir,
        &bin,
        &["chapters", "move", &book_id, "0", "--direction", "down"],
    );
    assert_eq!(moved.code, 0, "stderr: {}", moved.stderr);
    let second = cli(
        &data_dir,
        &bin,
        &[
            "convert",
            &book_id,
            "--voice",
            "es_ES-sharvard-medium",
            "--force",
            "--json",
        ],
    );
    assert_eq!(second.code, 0, "stderr: {}", second.stderr);
    let after = std::fs::read_to_string(&log_path).unwrap().lines().count();
    assert_eq!(
        after - initial,
        0,
        "reordering must reuse cached chapter audio"
    );
    let output = json_of(&second.stdout)["output_dir"]
        .as_str()
        .unwrap()
        .to_owned();
    let marks =
        json_of(&std::fs::read_to_string(Path::new(&output).join("book.marks.json")).unwrap());
    assert_eq!(marks["chapters"][0]["index"], 0);
    assert_eq!(marks["chapters"][0]["title"], "Dos");
    assert_eq!(marks["chapters"][0]["start_ms"], 0);
    assert_eq!(marks["chapters"][0]["end_ms"], 400);
    assert_eq!(marks["chapters"][1]["index"], 1);
    assert_eq!(marks["chapters"][1]["title"], "Uno");
    assert_eq!(marks["chapters"][1]["start_ms"], 400);
    assert_eq!(marks["chapters"][1]["end_ms"], 1000);
}

#[test]
fn exports_m4b_mp3_and_mixes_background_audio() {
    let directory = tempfile::tempdir().unwrap();
    let data_dir = directory.path().join("data");
    let bin = fake_tools(directory.path());
    let voice = make_voice(directory.path());
    let epub = Fixture::write(directory.path());
    let background = directory.path().join("ambient.ogg");
    std::fs::write(&background, b"ambient").unwrap();
    let imported = cli(
        &data_dir,
        &bin,
        &["import", epub.to_str().unwrap(), "--json"],
    );
    assert_eq!(imported.code, 0, "stderr: {}", imported.stderr);
    let book_id = json_of(&imported.stdout)["book_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let installed = cli(
        &data_dir,
        &bin,
        &["voices", "install", voice.to_str().unwrap(), "--json"],
    );
    assert_eq!(installed.code, 0, "stderr: {}", installed.stderr);

    let converted = cli(
        &data_dir,
        &bin,
        &[
            "convert",
            &book_id,
            "--voice",
            "es_ES-sharvard-medium",
            "--background",
            background.to_str().unwrap(),
            "--background-volume",
            "0.2",
            "--json",
        ],
    );
    assert_eq!(converted.code, 0, "stderr: {}", converted.stderr);
    let summary = json_of(&converted.stdout);
    let output_dir = PathBuf::from(summary["output_dir"].as_str().unwrap());
    let metadata = json_of(&std::fs::read_to_string(output_dir.join("metadata.json")).unwrap());
    assert_eq!(metadata["background_audio"], "ambient.ogg");
    let volume = metadata["background_volume"].as_f64().unwrap();
    assert!((volume - 0.2).abs() < 1e-4, "volume was {volume}");

    let export_dir = directory.path().join("audiobooks");
    let m4b = cli(
        &data_dir,
        &bin,
        &[
            "export",
            &book_id,
            "--to",
            export_dir.to_str().unwrap(),
            "--format",
            "m4b",
            "--json",
        ],
    );
    assert_eq!(m4b.code, 0, "stderr: {}", m4b.stderr);
    let m4b = json_of(&m4b.stdout);
    assert_eq!(m4b["format"], "M4B");
    assert_eq!(m4b["chapters"], 2);
    assert!(Path::new(m4b["path"].as_str().unwrap()).is_file());

    let mp3 = cli(
        &data_dir,
        &bin,
        &[
            "export",
            &book_id,
            "--to",
            export_dir.to_str().unwrap(),
            "--format",
            "mp3",
            "--force",
            "--json",
        ],
    );
    assert_eq!(mp3.code, 0, "stderr: {}", mp3.stderr);
    let mp3 = json_of(&mp3.stdout);
    assert_eq!(mp3["format"], "MP3");
    assert!(Path::new(mp3["path"].as_str().unwrap()).is_file());

    let duplicate = cli(
        &data_dir,
        &bin,
        &[
            "export",
            &book_id,
            "--to",
            export_dir.to_str().unwrap(),
            "--format",
            "m4b",
            "--json",
        ],
    );
    assert_ne!(duplicate.code, 0);
    let invalid = cli(
        &data_dir,
        &bin,
        &[
            "export",
            &book_id,
            "--to",
            export_dir.to_str().unwrap(),
            "--format",
            "m4b",
            "--zip",
        ],
    );
    assert_ne!(invalid.code, 0);
}
