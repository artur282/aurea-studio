use std::path::Path;

use aurea_core::{now_rfc3339, Book, CoreError, Id};
use serde_json::json;

use crate::workspace::Workspace;

/// Imports an EPUB, copies it into the library and stores its chapters and
/// sentences. Importing a file that is already in the library is a no-op.
pub fn run(workspace: &Workspace, path: &Path, as_json: bool) -> Result<(), CoreError> {
    let imported = aurea_import::import(path)?;
    let mut store = workspace.open_store()?;
    if let Some(existing) = store.find_book_by_hash(&imported.source_hash)? {
        if as_json {
            println!(
                "{}",
                json!({
                    "status": "duplicate",
                    "book_id": existing.id,
                    "title": existing.title,
                })
            );
        } else {
            println!(
                "Already in the library: {} ({})",
                existing.title, existing.id
            );
        }
        return Ok(());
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
        source_path: source_copy.clone(),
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

    let chapters = store.chapters(&book.id)?;
    let mut sentence_count = 0_usize;
    for chapter in &chapters {
        sentence_count += store.sentences(&chapter.id)?.len();
    }

    if as_json {
        println!(
            "{}",
            json!({
                "status": "imported",
                "book_id": book.id,
                "title": book.title,
                "author": book.author,
                "language": book.language,
                "chapters": chapters.len(),
                "sentences": sentence_count,
                "library_path": book_dir,
            })
        );
    } else {
        println!(
            "Imported {} ({}): {} chapters, {} sentences",
            book.title,
            book.id,
            chapters.len(),
            sentence_count
        );
        println!("Library: {}", book_dir.display());
    }
    Ok(())
}
