use aurea_core::{Book, CoreError, Id};
use aurea_pipeline::Workspace;
use serde_json::json;

fn require_book(store: &aurea_store::Store, book_id: &str) -> Result<Book, CoreError> {
    let id = Id::from(book_id);
    store
        .get_book(&id)?
        .ok_or_else(|| CoreError::NotFound(format!("book {book_id}")))
}

fn parse_voice(voice: &str) -> Option<String> {
    let trimmed = voice.trim();
    if trimmed.eq_ignore_ascii_case("none") || trimmed.eq_ignore_ascii_case("off") {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

fn find_chapter(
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

/// Shows the casting configuration of one book.
pub fn show(workspace: &Workspace, book_id: &str, json: bool) -> Result<(), CoreError> {
    let store = workspace.open_store_read_only()?;
    let book = require_book(&store, book_id)?;
    let dialogue_voice = store.dialogue_voice(&book.id)?;
    let chapters = store.chapters(&book.id)?;
    let mut chapter_rows = Vec::new();
    for chapter in &chapters {
        let voice = store.chapter_voice(&chapter.id)?;
        let overrides = store.sentence_voice_overrides(&chapter.id)?;
        let sentences: Vec<serde_json::Value> = overrides
            .iter()
            .map(|(sentence_id, voice)| {
                let index = store
                    .sentences(&chapter.id)?
                    .into_iter()
                    .find(|sentence| &sentence.id == sentence_id)
                    .map(|sentence| sentence.index)
                    .unwrap_or(0);
                Ok(json!({"index": index, "voice": voice})) as Result<serde_json::Value, CoreError>
            })
            .collect::<Result<_, CoreError>>()?;
        chapter_rows.push(json!({
            "index": chapter.index,
            "title": chapter.title,
            "voice": voice,
            "sentences": sentences,
        }));
    }
    if json {
        println!(
            "{}",
            json!({
                "book_id": book.id,
                "dialogue_voice": dialogue_voice,
                "chapters": chapter_rows,
            })
        );
    } else {
        println!(
            "Dialogue voice: {}",
            dialogue_voice.as_deref().unwrap_or("default")
        );
        for chapter in &chapters {
            let voice = store.chapter_voice(&chapter.id)?;
            println!(
                "{:02} {} [{}]",
                chapter.index + 1,
                chapter.title,
                voice.as_deref().unwrap_or("default")
            );
            for (sentence_id, sentence_voice) in store.sentence_voice_overrides(&chapter.id)? {
                if let Some(sentence) = store
                    .sentences(&chapter.id)?
                    .into_iter()
                    .find(|sentence| sentence.id == sentence_id)
                {
                    println!(
                        "   sentence {:02} -> {}",
                        sentence.index + 1,
                        sentence_voice
                    );
                }
            }
        }
    }
    Ok(())
}

/// Sets or clears the per-book dialogue voice.
pub fn dialogue(
    workspace: &Workspace,
    book_id: &str,
    voice: &str,
    json: bool,
) -> Result<(), CoreError> {
    let mut store = workspace.open_store_writable()?;
    let book = require_book(&store, book_id)?;
    let parsed = parse_voice(voice);
    store.set_dialogue_voice(&book.id, parsed.as_deref())?;
    if json {
        println!(
            "{}",
            json!({"status": "updated", "book_id": book.id, "dialogue_voice": parsed})
        );
    } else {
        println!("Dialogue voice: {}", parsed.as_deref().unwrap_or("default"));
    }
    Ok(())
}

/// Sets or clears a chapter voice override.
pub fn chapter(
    workspace: &Workspace,
    book_id: &str,
    index: u32,
    voice: &str,
    json: bool,
) -> Result<(), CoreError> {
    let mut store = workspace.open_store_writable()?;
    let book = require_book(&store, book_id)?;
    let chapter = find_chapter(&store, &book.id, index)?;
    let parsed = parse_voice(voice);
    store.set_chapter_voice(&chapter.id, parsed.as_deref())?;
    if json {
        println!(
            "{}",
            json!({"status": "updated", "chapter": index, "voice": parsed})
        );
    } else {
        println!(
            "Chapter {}: {}",
            index + 1,
            parsed.as_deref().unwrap_or("default")
        );
    }
    Ok(())
}

/// Sets or clears one sentence voice override.
pub fn sentence(
    workspace: &Workspace,
    book_id: &str,
    chapter_index: u32,
    sentence_index: u32,
    voice: &str,
    json: bool,
) -> Result<(), CoreError> {
    let mut store = workspace.open_store_writable()?;
    let book = require_book(&store, book_id)?;
    let chapter = find_chapter(&store, &book.id, chapter_index)?;
    let sentence = store
        .sentences(&chapter.id)?
        .into_iter()
        .find(|sentence| sentence.index == sentence_index)
        .ok_or_else(|| CoreError::NotFound(format!("sentence {sentence_index}")))?;
    let parsed = parse_voice(voice);
    store.set_sentence_voice(&sentence.id, parsed.as_deref())?;
    if json {
        println!(
            "{}",
            json!({
                "status": "updated",
                "chapter": chapter_index,
                "sentence": sentence_index,
                "voice": parsed,
            })
        );
    } else {
        println!(
            "Chapter {} sentence {}: {}",
            chapter_index + 1,
            sentence_index + 1,
            parsed.as_deref().unwrap_or("default")
        );
    }
    Ok(())
}
