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

/// Lists a book's pronunciation dictionary.
pub fn list(workspace: &Workspace, book_id: &str, json: bool) -> Result<(), CoreError> {
    let store = workspace.open_store_read_only()?;
    let id = require_book(&store, book_id)?;
    let entries = store.pronunciations(&id)?;
    if json {
        let rows: Vec<_> = entries
            .iter()
            .map(|entry| json!({"pattern": entry.pattern, "replacement": entry.replacement}))
            .collect();
        println!("{}", json!(rows));
    } else if entries.is_empty() {
        println!("No pronunciation entries.");
    } else {
        for entry in entries {
            println!("{} -> {}", entry.pattern, entry.replacement);
        }
    }
    Ok(())
}

/// Adds or updates one pronunciation entry.
pub fn set(
    workspace: &Workspace,
    book_id: &str,
    pattern: &str,
    replacement: &str,
    json: bool,
) -> Result<(), CoreError> {
    let mut store = workspace.open_store_writable()?;
    let id = require_book(&store, book_id)?;
    let entry = store.set_pronunciation(&id, pattern, replacement)?;
    if json {
        println!(
            "{}",
            json!({"status": "saved", "pattern": entry.pattern, "replacement": entry.replacement})
        );
    } else {
        println!("{} -> {}", entry.pattern, entry.replacement);
    }
    Ok(())
}

/// Removes one pronunciation entry.
pub fn remove(workspace: &Workspace, book_id: &str, pattern: &str) -> Result<(), CoreError> {
    let mut store = workspace.open_store_writable()?;
    let id = require_book(&store, book_id)?;
    if store.remove_pronunciation(&id, pattern)? {
        println!("Removed {pattern}");
    } else {
        println!("Not found: {pattern}");
    }
    Ok(())
}
