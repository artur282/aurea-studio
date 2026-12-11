use std::path::Path;

use aurea_core::CoreError;
use aurea_pipeline::{import_book_with, ImportOptions, ImportStatus, Workspace};
use serde_json::json;

/// Imports an EPUB or PDF through the shared library service.
pub fn run(
    workspace: &Workspace,
    path: &Path,
    ocr_language: Option<&str>,
    no_ocr: bool,
    as_json: bool,
) -> Result<(), CoreError> {
    let mut options = ImportOptions::default();
    if let Some(language) = ocr_language {
        options = options.with_ocr_language(language);
    }
    if no_ocr {
        options = options.without_ocr();
    }
    let summary = import_book_with(workspace, path, &options)?;
    if as_json {
        let payload = match summary.status {
            ImportStatus::Imported => json!({
                "status": "imported",
                "book_id": summary.book.id,
                "title": summary.book.title,
                "author": summary.book.author,
                "language": summary.book.language,
                "chapters": summary.chapters,
                "sentences": summary.sentences,
                "library_path": summary.library_path,
            }),
            ImportStatus::Duplicate => json!({
                "status": "duplicate",
                "book_id": summary.book.id,
                "title": summary.book.title,
            }),
        };
        println!("{payload}");
        return Ok(());
    }
    match summary.status {
        ImportStatus::Imported => {
            println!(
                "Imported {} ({}): {} chapters, {} sentences",
                summary.book.title, summary.book.id, summary.chapters, summary.sentences
            );
            println!("Library: {}", summary.library_path.display());
        }
        ImportStatus::Duplicate => {
            println!(
                "Already in the library: {} ({})",
                summary.book.title, summary.book.id
            );
        }
    }
    Ok(())
}
