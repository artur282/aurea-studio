use std::path::{Path, PathBuf};

use aurea_core::{now_rfc3339, Book, CoreError, Id, Voice};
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
