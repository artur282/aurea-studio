use aurea_core::{CoreError, Id};
use aurea_pipeline::Workspace;
use serde_json::json;

fn require_book(store: &aurea_store::Store, book_id: &str) -> Result<Id, CoreError> {
    let id = Id::from(book_id);
    if store.get_book(&id)?.is_none() {
        return Err(CoreError::NotFound(format!("book {book_id}")));
    }
    Ok(id)
}

fn chapter_at(
    store: &aurea_store::Store,
    book_id: &Id,
    index: u32,
) -> Result<aurea_core::Chapter, CoreError> {
    store
        .chapters(book_id)?
        .into_iter()
        .find(|chapter| chapter.index == index)
        .ok_or_else(|| CoreError::NotFound(format!("chapter {index}")))
}

/// Lists chapters and any text changes relative to the imported source.
pub fn show(workspace: &Workspace, book_id: &str, json: bool) -> Result<(), CoreError> {
    let store = workspace.open_store_read_only()?;
    let id = require_book(&store, book_id)?;
    let chapters = store.chapters(&id)?;
    let mut rows = Vec::new();
    for chapter in &chapters {
        let sentences = store.sentences(&chapter.id)?;
        let changes = store.chapter_changes(&chapter.id)?;
        rows.push(json!({
            "index": chapter.index,
            "title": chapter.title,
            "sentences": sentences.len(),
            "edited": store.chapter_is_edited(&chapter.id)?,
            "changes": {
                "title_original": changes.title_original,
                "sentences": changes.sentences.iter().map(|change| json!({
                    "index": change.index,
                    "original": change.original,
                    "current": change.current,
                })).collect::<Vec<_>>(),
            }
        }));
    }
    if json {
        println!("{}", json!({"book_id": id, "chapters": rows}));
    } else {
        for chapter in &chapters {
            println!(
                "{:02} {} ({} sentences){}",
                chapter.index + 1,
                chapter.title,
                store.sentences(&chapter.id)?.len(),
                if store.chapter_is_edited(&chapter.id)? {
                    " *"
                } else {
                    ""
                }
            );
            let changes = store.chapter_changes(&chapter.id)?;
            if let Some(original) = changes.title_original {
                println!("   title: {original} -> {}", changes.title_current);
            }
            for change in changes.sentences {
                println!(
                    "   sentence {:02}: {} -> {}",
                    change.index + 1,
                    change.original,
                    change.current
                );
            }
        }
    }
    Ok(())
}

/// Moves a chapter up or down.
pub fn move_chapter(
    workspace: &Workspace,
    book_id: &str,
    index: u32,
    direction: &str,
) -> Result<(), CoreError> {
    let mut store = workspace.open_store_writable()?;
    let id = require_book(&store, book_id)?;
    let chapters = store.chapters(&id)?;
    let position = chapters
        .iter()
        .position(|chapter| chapter.index == index)
        .ok_or_else(|| CoreError::NotFound(format!("chapter {index}")))?;
    let target = match direction {
        "up" => position.checked_sub(1),
        "down" => {
            let next = position + 1;
            (next < chapters.len()).then_some(next)
        }
        other => {
            return Err(CoreError::InvalidInput(format!(
                "direction must be 'up' or 'down', got '{other}'"
            )))
        }
    }
    .ok_or_else(|| CoreError::InvalidInput(format!("cannot move chapter {direction}")))?;
    let mut order: Vec<Id> = chapters.into_iter().map(|chapter| chapter.id).collect();
    order.swap(position, target);
    store.reorder_chapters(&id, &order)?;
    println!("Chapter {} moved {direction}.", index + 1);
    Ok(())
}

/// Merges a chapter with the next one.
pub fn merge(workspace: &Workspace, book_id: &str, index: u32) -> Result<(), CoreError> {
    let mut store = workspace.open_store_writable()?;
    let id = require_book(&store, book_id)?;
    let chapter = chapter_at(&store, &id, index)?;
    store.merge_with_next(&chapter.id)?;
    println!("Chapter {} merged with the next chapter.", index + 1);
    Ok(())
}

/// Splits a chapter before the given 1-based sentence number.
pub fn split(
    workspace: &Workspace,
    book_id: &str,
    index: u32,
    at: u32,
    title: Option<&str>,
) -> Result<(), CoreError> {
    let mut store = workspace.open_store_writable()?;
    let id = require_book(&store, book_id)?;
    let chapter = chapter_at(&store, &id, index)?;
    if at < 2 {
        return Err(CoreError::InvalidInput(
            "the new chapter must start at sentence 2 or later".to_owned(),
        ));
    }
    let default_title = format!("{} (cont.)", chapter.title);
    let new_title = title.unwrap_or(&default_title);
    let new_id = store.split_chapter(&chapter.id, at - 1, new_title)?;
    println!(
        "Split chapter {} at sentence {}: new chapter {} is '{}'.",
        index + 1,
        at,
        new_id,
        new_title
    );
    Ok(())
}
