use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use aurea_core::{now_rfc3339, Book, CoreError, Id, JobStatus, Voice};
use aurea_tts::VoiceInfo;

use crate::Workspace;

/// Whether an import added a book or found it already in the library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportStatus {
    Imported,
    Duplicate,
}

/// Result of importing one file through the library service.
#[derive(Debug, Clone)]
pub struct ImportSummary {
    pub status: ImportStatus,
    pub book: Book,
    pub chapters: usize,
    pub sentences: usize,
    pub library_path: PathBuf,
}

/// Imports an EPUB or PDF with the default options, copies it into the
/// library and stores its chapters and sentences. Duplicate content is
/// reported, never inserted twice.
pub fn import_book(workspace: &Workspace, path: &Path) -> Result<ImportSummary, CoreError> {
    import_book_with(workspace, path, &aurea_import::ImportOptions::default())
}

/// Imports an EPUB or PDF with explicit limits and OCR options.
pub fn import_book_with(
    workspace: &Workspace,
    path: &Path,
    options: &aurea_import::ImportOptions,
) -> Result<ImportSummary, CoreError> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        import_book_inner(workspace, path, options)
    })) {
        Ok(result) => result,
        Err(payload) => Err(CoreError::Import(format!(
            "unexpected import failure in {}: {}",
            path.display(),
            panic_message(payload.as_ref())
        ))),
    }
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(message) = payload.downcast_ref::<&str>() {
        (*message).to_owned()
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message.clone()
    } else {
        "unknown panic".to_owned()
    }
}

fn import_book_inner(
    workspace: &Workspace,
    path: &Path,
    options: &aurea_import::ImportOptions,
) -> Result<ImportSummary, CoreError> {
    let imported = aurea_import::import_with(path, options)?;
    let mut store = workspace.open_store_writable()?;
    if let Some(existing) = store.find_book_by_hash(&imported.source_hash)? {
        return summary(workspace, &store, existing, ImportStatus::Duplicate);
    }

    workspace.ensure_library()?;
    let id = Id::new();
    let book_dir = workspace.library_dir().join(id.as_str());
    std::fs::create_dir_all(&book_dir)?;

    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("epub");
    let source_copy = book_dir.join(format!("source.{extension}"));
    std::fs::copy(path, &source_copy)?;
    let cover_path = match &imported.cover {
        Some(cover) => {
            let cover_path = book_dir.join(format!("cover.{}", cover.extension));
            std::fs::write(&cover_path, &cover.data)?;
            Some(cover_path)
        }
        None => None,
    };

    let now = now_rfc3339();
    let language = imported.language.clone();
    let book = Book {
        id: id.clone(),
        title: imported.title.clone(),
        author: imported.author.clone(),
        language: language.clone(),
        cover_path,
        source_path: source_copy,
        source_hash: imported.source_hash.clone(),
        created_at: now.clone(),
        updated_at: now,
    };
    if let Err(error) = store.insert_book(
        &book,
        &imported.chapters,
        language.as_deref().unwrap_or("und"),
    ) {
        let _ = std::fs::remove_dir_all(&book_dir);
        return Err(error);
    }
    summary(workspace, &store, book, ImportStatus::Imported)
}

/// Result of scanning a folder for EPUB and PDF files.
#[derive(Debug, Clone, Default)]
pub struct FolderImportSummary {
    pub scanned: usize,
    pub imported: Vec<ImportSummary>,
    pub duplicates: usize,
    pub failed: Vec<(PathBuf, String)>,
}

/// Finds every EPUB or PDF under a folder (recursively, skipping hidden
/// directories), sorted by path.
pub fn find_book_files(folder: &Path) -> Result<Vec<PathBuf>, CoreError> {
    let mut files = Vec::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let entries = std::fs::read_dir(&directory).map_err(|error| {
            CoreError::Io(format!("cannot read {}: {error}", directory.display()))
        })?;
        for entry in entries {
            let entry = entry.map_err(|error| CoreError::Io(error.to_string()))?;
            let path = entry.path();
            let file_type = entry
                .file_type()
                .map_err(|error| CoreError::Io(error.to_string()))?;
            if file_type.is_dir() {
                let hidden = entry
                    .file_name()
                    .to_str()
                    .is_some_and(|name| name.starts_with('.'));
                if !hidden {
                    pending.push(path);
                }
            } else if file_type.is_file() && is_book_file(&path) {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}

fn is_book_file(path: &Path) -> bool {
    path.extension()
        .and_then(OsStr::to_str)
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("epub") || extension.eq_ignore_ascii_case("pdf")
        })
}

/// Imports every EPUB and PDF found under `folder`. A failed file is
/// recorded without aborting the rest of the scan.
pub fn import_folder(
    workspace: &Workspace,
    folder: &Path,
) -> Result<FolderImportSummary, CoreError> {
    let files = find_book_files(folder)?;
    let mut result = FolderImportSummary {
        scanned: files.len(),
        ..FolderImportSummary::default()
    };
    for file in files {
        match import_book(workspace, &file) {
            Ok(summary) => match summary.status {
                ImportStatus::Imported => result.imported.push(summary),
                ImportStatus::Duplicate => result.duplicates += 1,
            },
            Err(error) => result.failed.push((file, error.to_string())),
        }
    }
    Ok(result)
}

fn summary(
    workspace: &Workspace,
    store: &aurea_store::Store,
    book: Book,
    status: ImportStatus,
) -> Result<ImportSummary, CoreError> {
    let chapters = store.chapters(&book.id)?;
    let mut sentences = 0_usize;
    for chapter in &chapters {
        sentences += store.sentences(&chapter.id)?.len();
    }
    Ok(ImportSummary {
        status,
        library_path: workspace.library_dir().join(book.id.as_str()),
        chapters: chapters.len(),
        sentences,
        book,
    })
}

/// Copies a local Piper voice into the workspace and caches it in the store.
pub fn install_voice(workspace: &Workspace, source: &Path) -> Result<VoiceInfo, CoreError> {
    std::fs::create_dir_all(workspace.voices_dir())?;
    let info = aurea_tts::install_voice(source, &workspace.voices_dir())?;
    record_voice(workspace, &info)?;
    Ok(info)
}

/// Removes an installed voice from the workspace and from the cached store
/// record, clearing the default voice setting when it pointed at that voice.
pub fn remove_voice(workspace: &Workspace, id: &str) -> Result<(), CoreError> {
    let removed = aurea_tts::remove_voice(&workspace.voices_dir(), id)?;
    let mut store = workspace.open_store_writable()?;
    let recorded = store.remove_voice(id)?;
    if !removed && !recorded {
        return Err(CoreError::NotFound(format!("voice {id}")));
    }
    let mut settings = crate::Settings::load(&store)?;
    if settings.default_voice.as_deref() == Some(id) {
        settings.default_voice = None;
        settings.save(&mut store)?;
    }
    Ok(())
}

/// Removes a conversion job from the press log and cleans its temp folder.
/// Converted output files are left untouched.
pub fn remove_job(workspace: &Workspace, id: &str) -> Result<(), CoreError> {
    let job_id = Id::from(id);
    let mut store = workspace.open_store_writable()?;
    let job = store
        .get_job(&job_id)?
        .ok_or_else(|| CoreError::NotFound(format!("job {id}")))?;
    if job.status == JobStatus::Running {
        return Err(CoreError::InvalidInput(
            "cannot remove a running job; pause it first".to_owned(),
        ));
    }
    store.delete_job(&job_id)?;
    let temp = workspace.temp_dir().join(job.id.as_str());
    if temp.is_dir() {
        let _ = std::fs::remove_dir_all(&temp);
    }
    Ok(())
}

/// Caches an already-downloaded voice in the store.
pub fn record_voice(workspace: &Workspace, info: &VoiceInfo) -> Result<(), CoreError> {
    let mut store = workspace.open_store_writable()?;
    store.upsert_voice(&Voice {
        id: info.id.clone(),
        name: info.name.clone(),
        language: info.language.clone(),
        quality: info.quality.clone(),
        path: info.path.clone(),
        sample_rate: info.sample_rate,
        installed_at: now_rfc3339(),
    })?;
    Ok(())
}

/// Lists installed voices from the workspace voices folder.
pub fn list_voices(workspace: &Workspace) -> Result<Vec<VoiceInfo>, CoreError> {
    aurea_tts::list_voices(&workspace.voices_dir())
}

/// Installs voices shipped inside the current package, if any.
pub fn install_bundled_voices(workspace: &Workspace) -> Result<usize, CoreError> {
    match aurea_tts::bundled_voices_dir() {
        Some(directory) => install_bundled_voices_from(workspace, &directory),
        None => Ok(0),
    }
}

/// Copies and registers each missing voice from a bundled directory. Existing
/// voices are never overwritten, so repeated starts are cheap and idempotent.
pub fn install_bundled_voices_from(
    workspace: &Workspace,
    bundled_dir: &Path,
) -> Result<usize, CoreError> {
    let voices = aurea_tts::list_voices(bundled_dir)?;
    if voices.is_empty() {
        return Ok(0);
    }
    std::fs::create_dir_all(workspace.voices_dir())?;
    let mut installed = 0;
    for voice in voices {
        if workspace.voices_dir().join(&voice.id).exists() {
            continue;
        }
        let source = bundled_dir.join(&voice.id);
        let info = aurea_tts::install_voice(&source, &workspace.voices_dir())?;
        record_voice(workspace, &info)?;
        installed += 1;
    }
    Ok(installed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn write_epub(path: &Path, title: &str) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        let file = std::fs::File::create(path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let stored = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        let deflated = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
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
        writer
            .write_all(
                format!(
                    r#"<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
<dc:title>{title}</dc:title><dc:creator>Ana</dc:creator><dc:language>es</dc:language>
</metadata>
<manifest><item id="c1" href="text/ch1.xhtml" media-type="application/xhtml+xml"/></manifest>
<spine><itemref idref="c1"/></spine>
</package>"#
                )
                .as_bytes(),
            )
            .unwrap();
        writer.start_file("OEBPS/text/ch1.xhtml", deflated).unwrap();
        writer
            .write_all(
                b"<html xmlns=\"http://www.w3.org/1999/xhtml\"><head><title>Uno</title></head><body><h1>Uno</h1><p>Primera frase.</p></body></html>",
            )
            .unwrap();
        writer.finish().unwrap();
    }

    #[test]
    fn scans_a_folder_recursively_and_reports_results() {
        let directory = tempfile::tempdir().unwrap();
        let workspace = Workspace::from_root(directory.path().join("data"));
        let incoming = directory.path().join("incoming");
        std::fs::create_dir_all(incoming.join("nested")).unwrap();
        std::fs::create_dir_all(incoming.join(".hidden")).unwrap();
        write_epub(&incoming.join("one.epub"), "One");
        write_epub(&incoming.join("nested/two.EPUB"), "Two");
        write_epub(&incoming.join(".hidden/skipped.epub"), "Hidden");
        std::fs::write(incoming.join("notes.txt"), b"ignored").unwrap();
        std::fs::write(incoming.join("broken.epub"), b"not an epub").unwrap();

        let summary = import_folder(&workspace, &incoming).unwrap();
        assert_eq!(summary.scanned, 3);
        assert_eq!(summary.imported.len(), 2);
        assert_eq!(summary.duplicates, 0);
        assert_eq!(summary.failed.len(), 1);

        let again = import_folder(&workspace, &incoming).unwrap();
        assert_eq!(again.scanned, 3);
        assert!(again.imported.is_empty());
        assert_eq!(again.duplicates, 2);
        assert_eq!(again.failed.len(), 1);

        let store = workspace.open_store().unwrap();
        assert_eq!(store.list_books().unwrap().len(), 2);
        assert_eq!(find_book_files(&incoming).unwrap().len(), 3);
    }

    #[test]
    fn removes_installed_voice_and_clears_default_setting() {
        let directory = tempfile::tempdir().unwrap();
        let workspace = Workspace::from_root(directory.path().join("data"));
        let source = directory.path().join("source");
        fake_voice(&source, "es_ES-test-low");
        let info = install_voice(&workspace, &source.join("es_ES-test-low")).unwrap();
        assert_eq!(info.id, "es_ES-test-low");

        let mut store = workspace.open_store().unwrap();
        let mut settings = crate::Settings {
            default_voice: Some("es_ES-test-low".to_owned()),
            ..Default::default()
        };
        settings.save(&mut store).unwrap();
        drop(store);

        remove_voice(&workspace, "es_ES-test-low").unwrap();
        assert!(!workspace.voices_dir().join("es_ES-test-low").exists());
        let store = workspace.open_store().unwrap();
        assert!(store.list_voices().unwrap().is_empty());
        assert_eq!(crate::Settings::load(&store).unwrap().default_voice, None);
        drop(store);

        assert!(matches!(
            remove_voice(&workspace, "es_ES-test-low"),
            Err(CoreError::NotFound(_))
        ));
    }

    #[test]
    fn removes_a_paused_job_and_keeps_output_but_refuses_running() {
        use aurea_core::Job;
        let directory = tempfile::tempdir().unwrap();
        let workspace = Workspace::from_root(directory.path().join("data"));
        let mut store = workspace.open_store().unwrap();
        let now = now_rfc3339();
        let book = Book {
            id: Id::from("book-1"),
            title: "Book".to_owned(),
            author: None,
            language: Some("es".to_owned()),
            cover_path: None,
            source_path: PathBuf::from("book.epub"),
            source_hash: "hash".to_owned(),
            created_at: now.clone(),
            updated_at: now.clone(),
        };
        store.insert_book(&book, &[], "es").unwrap();
        let output_dir = directory.path().join("out");
        std::fs::create_dir_all(&output_dir).unwrap();
        std::fs::write(output_dir.join("book.opus"), b"keep").unwrap();
        let temp_dir = workspace.temp_dir().join("job-paused");
        std::fs::create_dir_all(&temp_dir).unwrap();
        std::fs::write(temp_dir.join("scratch"), b"tmp").unwrap();
        let paused = Job {
            id: Id::from("job-paused"),
            book_id: book.id.clone(),
            voice_id: "voice".to_owned(),
            speed: 1.0,
            status: JobStatus::Paused,
            progress: 0.4,
            output_dir: output_dir.clone(),
            error: None,
            created_at: now.clone(),
            updated_at: now.clone(),
        };
        store.insert_job(&paused).unwrap();
        let running = Job {
            id: Id::from("job-running"),
            book_id: book.id.clone(),
            voice_id: "voice".to_owned(),
            speed: 1.0,
            status: JobStatus::Queued,
            progress: 0.0,
            output_dir: output_dir.clone(),
            error: None,
            created_at: now.clone(),
            updated_at: now.clone(),
        };
        store.insert_job(&running).unwrap();
        let mut running = running;
        running.status = JobStatus::Running;
        store.update_job(&running).unwrap();
        drop(store);

        assert!(matches!(
            remove_job(&workspace, "job-running"),
            Err(CoreError::InvalidInput(_))
        ));
        remove_job(&workspace, "job-paused").unwrap();
        assert!(!temp_dir.exists());
        assert!(output_dir.join("book.opus").is_file());
        let store = workspace.open_store().unwrap();
        assert!(store.get_job(&paused.id).unwrap().is_none());
        assert!(store.get_job(&running.id).unwrap().is_some());
        drop(store);
        assert!(matches!(
            remove_job(&workspace, "missing"),
            Err(CoreError::NotFound(_))
        ));
    }

    fn fake_voice(directory: &Path, id: &str) {
        let voice = directory.join(id);
        std::fs::create_dir_all(&voice).unwrap();
        std::fs::write(voice.join("voice.onnx"), b"onnx").unwrap();
        std::fs::write(
            voice.join("voice.onnx.json"),
            br#"{"audio":{"sample_rate":16000}}"#,
        )
        .unwrap();
    }

    #[test]
    fn installs_bundled_voices_once_and_registers_them() {
        let directory = tempfile::tempdir().unwrap();
        let workspace = Workspace::from_root(directory.path().join("data"));
        let bundled = directory.path().join("bundled");
        fake_voice(&bundled, "es_ES-test-low");

        assert_eq!(
            install_bundled_voices_from(&workspace, &bundled).unwrap(),
            1
        );
        let store = workspace.open_store().unwrap();
        assert_eq!(store.list_voices().unwrap().len(), 1);
        drop(store);

        assert_eq!(
            install_bundled_voices_from(&workspace, &bundled).unwrap(),
            0
        );
    }
}
