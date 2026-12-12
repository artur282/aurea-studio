use aurea_core::CoreError;
use serde_json::json;

use aurea_pipeline::Workspace;

/// Lists every book in the library.
pub fn list(workspace: &Workspace, as_json: bool) -> Result<(), CoreError> {
    let store = workspace.open_store_read_only()?;
    let books = store.list_books()?;
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&books).unwrap_or_default()
        );
        return Ok(());
    }
    if books.is_empty() {
        println!("The library is empty. Import a book with `aurea-studio import <file.epub>`.");
        return Ok(());
    }
    println!("{:<38} {:<32} {:<6} AUTHOR", "ID", "TITLE", "LANG");
    for book in books {
        let title: String = book.title.chars().take(30).collect();
        println!(
            "{:<38} {:<32} {:<6} {}",
            book.id.as_str(),
            title,
            book.language.as_deref().unwrap_or("-"),
            book.author.as_deref().unwrap_or("-"),
        );
    }
    Ok(())
}

/// Shows one book with its chapters and jobs.
pub fn show(workspace: &Workspace, id: &str, as_json: bool) -> Result<(), CoreError> {
    let store = workspace.open_store_read_only()?;
    let book_id = aurea_core::Id::from(id);
    let book = store
        .get_book(&book_id)?
        .ok_or_else(|| CoreError::NotFound(format!("book {id}")))?;
    let chapters = store.chapters(&book.id)?;
    let jobs = store.list_jobs_for_book(&book.id)?;
    let mut chapter_rows = Vec::new();
    for chapter in &chapters {
        let sentence_count = store.sentences(&chapter.id)?.len();
        chapter_rows.push(json!({
            "index": chapter.index,
            "title": chapter.title,
            "sentences": sentence_count,
        }));
    }
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "book": book,
                "chapters": chapter_rows,
                "jobs": jobs,
            }))
            .unwrap_or_default()
        );
        return Ok(());
    }
    println!("{} ({})", book.title, book.id);
    println!(
        "Author: {}  Language: {}",
        book.author.as_deref().unwrap_or("-"),
        book.language.as_deref().unwrap_or("-")
    );
    println!("Source: {}", book.source_path.display());
    println!(
        "Cover: {}",
        book.cover_path
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "-".to_owned())
    );
    println!("Chapters:");
    for row in chapter_rows {
        println!(
            "  {:>3}. {:<40} {:>5} sentences",
            row["index"], row["title"], row["sentences"]
        );
    }
    if jobs.is_empty() {
        println!("Jobs: none");
    } else {
        println!("Jobs:");
        for job in jobs {
            println!(
                "  {} {:<10} {:>3}%  {}",
                job.id,
                job.status,
                (job.progress * 100.0).round() as u32,
                job.voice_id
            );
        }
    }
    Ok(())
}

/// Deletes a book and its library folder. It refuses without `--yes`.
pub fn delete(workspace: &Workspace, id: &str, confirm: bool) -> Result<(), CoreError> {
    if !confirm {
        return Err(CoreError::InvalidInput(
            "refusing to delete without --yes".to_owned(),
        ));
    }
    let mut store = workspace.open_store()?;
    let book_id = aurea_core::Id::from(id);
    let book = store
        .get_book(&book_id)?
        .ok_or_else(|| CoreError::NotFound(format!("book {id}")))?;
    if !store.delete_book(&book.id)? {
        return Err(CoreError::NotFound(format!("book {id}")));
    }
    let book_dir = workspace.library_dir().join(book.id.as_str());
    if book_dir.starts_with(workspace.library_dir()) && book_dir.exists() {
        std::fs::remove_dir_all(&book_dir)?;
    }
    println!("Deleted {} ({})", book.title, book.id);
    Ok(())
}
