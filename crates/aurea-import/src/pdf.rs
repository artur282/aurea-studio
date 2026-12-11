//! Text PDF import.
//!
//! The importer extracts the text layer page by page and maps every page with
//! text to one chapter. Scanned PDFs without a text layer are rejected with a
//! clear error instead of producing an empty book.

use std::path::Path;

use aurea_core::{CoreError, ImportedBook, ImportedChapter};
use lopdf::Document;

use super::{normalize_page_text, sha256_hex, ImportOptions};

pub(super) fn import(path: &Path, options: &ImportOptions) -> Result<ImportedBook, CoreError> {
    let bytes = std::fs::read(path).map_err(|error| {
        CoreError::InvalidInput(format!("cannot read {}: {error}", path.display()))
    })?;
    let source_hash = sha256_hex(&bytes);
    let source_path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());

    let document = Document::load_mem(&bytes)
        .map_err(|error| CoreError::Import(format!("invalid PDF: {error}")))?;
    if document.is_encrypted() {
        return Err(CoreError::Encrypted(
            "the PDF is password-protected; remove the password before importing".to_owned(),
        ));
    }

    let title = pdf_info(&document, b"Title")
        .or_else(|| {
            path.file_stem()
                .and_then(|stem| stem.to_str())
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "Untitled".to_owned());
    let author = pdf_info(&document, b"Author");
    let language = options.language_hint.clone();

    let pages = pdf_extract::extract_text_from_mem_by_pages(&bytes).map_err(|error| {
        let message = error.to_string();
        if message.to_ascii_lowercase().contains("encrypt") {
            CoreError::Encrypted(format!("the PDF is encrypted: {message}"))
        } else {
            CoreError::Import(format!("cannot extract the PDF text layer: {message}"))
        }
    })?;

    let mut chapters = Vec::new();
    for (position, page) in pages.iter().enumerate() {
        let paragraphs = page_paragraphs(page);
        if paragraphs.is_empty() {
            continue;
        }
        chapters.push(ImportedChapter {
            title: format!("Page {}", position + 1),
            paragraphs,
        });
    }
    if chapters.is_empty() {
        return Err(CoreError::UnsupportedFormat(
            "the PDF has no extractable text layer; scanned PDFs need OCR".to_owned(),
        ));
    }

    Ok(ImportedBook {
        title,
        author,
        language,
        source_path,
        source_hash,
        cover: None,
        chapters,
    })
}

fn pdf_info(document: &Document, key: &[u8]) -> Option<String> {
    let info = document.trailer.get(b"Info").ok()?;
    let dictionary = match info {
        lopdf::Object::Reference(id) => document.get_object(*id).ok()?.as_dict().ok()?,
        other => other.as_dict().ok()?,
    };
    let value = dictionary.get(key).ok()?;
    let text = match value {
        lopdf::Object::String(bytes, _) => String::from_utf8_lossy(bytes).into_owned(),
        _ => return None,
    };
    let text = text.trim().to_owned();
    (!text.is_empty()).then_some(text)
}

/// Groups the extracted page text into paragraphs. A blank line starts a new
/// paragraph; hard-wrapped lines are joined, and a hyphenated line break is
/// healed. Every paragraph is normalized by the shared core rules.
fn page_paragraphs(page: &str) -> Vec<String> {
    let mut paragraphs = Vec::new();
    let mut current = String::new();
    for line in page.lines() {
        let line = line.trim();
        if line.is_empty() {
            push_paragraph(&mut paragraphs, &mut current);
            continue;
        }
        if current.is_empty() {
            current.push_str(line);
        } else if current.ends_with('-') && starts_lowercase(line) {
            current.pop();
            current.push_str(line);
        } else {
            current.push(' ');
            current.push_str(line);
        }
    }
    push_paragraph(&mut paragraphs, &mut current);
    paragraphs
        .into_iter()
        .map(|paragraph| normalize_page_text(&paragraph))
        .filter(|paragraph| !paragraph.is_empty())
        .collect()
}

fn starts_lowercase(line: &str) -> bool {
    line.chars().next().is_some_and(char::is_lowercase)
}

fn push_paragraph(paragraphs: &mut Vec<String>, current: &mut String) {
    let paragraph = current.trim();
    if !paragraph.is_empty() {
        paragraphs.push(paragraph.to_owned());
        current.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heals_hard_wrapped_and_hyphenated_lines() {
        let page = "La casa estaba\nlejos del pue-\nblo.\n\nOtra frase.";
        assert_eq!(
            page_paragraphs(page),
            vec!["La casa estaba lejos del pueblo.", "Otra frase."]
        );
    }

    #[test]
    fn ignores_blank_pages() {
        assert!(page_paragraphs("  \n\n ").is_empty());
    }
}
