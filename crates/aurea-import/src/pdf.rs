//! PDF import with a text-layer fast path and a per-page OCR fallback.
//!
//! The importer extracts the text layer page by page and maps every page with
//! text to one chapter. When OCR is enabled, mixed PDFs keep their text pages
//! untouched and image-only pages are rendered with Poppler and recognized with
//! Tesseract; fully scanned PDFs go through the same fallback.

use std::path::Path;

use aurea_core::{CoreError, ImportedBook, ImportedChapter};
use lopdf::Document;

use super::{normalize_page_text, ocr, sha256_hex, ImportOptions};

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

    let page_count = document.get_pages().len();
    let mut pages = pages;
    if pages.len() < page_count {
        pages.resize(page_count, String::new());
    }
    let mut paragraphs_by_page: Vec<Vec<String>> =
        pages.iter().map(|page| page_paragraphs(page)).collect();

    // Mixed PDFs keep text-layer pages untouched and OCR only image-only pages;
    // PDFs where every page has text never invoke Poppler or Tesseract.
    let needs_ocr = options.ocr && paragraphs_by_page.iter().any(Vec::is_empty);
    let rendered = if needs_ocr {
        Some(ocr::render_pages(path, options.ocr_dpi)?)
    } else {
        None
    };
    let ocr_language = ocr::language_for(options);
    let mut ocr_used = false;
    if let Some(rendered) = &rendered {
        for (position, paragraphs) in paragraphs_by_page.iter_mut().enumerate() {
            if !paragraphs.is_empty() {
                continue;
            }
            let Some(image) = rendered.image(position) else {
                continue;
            };
            let text = ocr::page_text(image, &ocr_language)?;
            *paragraphs = page_paragraphs(&text);
            ocr_used = true;
        }
    }

    let mut chapters = Vec::new();
    for (position, paragraphs) in paragraphs_by_page.into_iter().enumerate() {
        if paragraphs.is_empty() {
            continue;
        }
        chapters.push(ImportedChapter {
            title: format!("Page {}", position + 1),
            paragraphs,
        });
    }
    if chapters.is_empty() {
        let message = if ocr_used {
            "OCR found no text in the PDF; check the scan quality or the OCR language"
        } else if options.ocr {
            "the PDF has no extractable text layer and OCR produced no text"
        } else {
            "the PDF has no extractable text layer; image-only PDFs need OCR"
        };
        return Err(CoreError::UnsupportedFormat(message.to_owned()));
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
        lopdf::Object::String(bytes, _) => decode_pdf_text(bytes),
        _ => return None,
    };
    let text = text.trim().to_owned();
    (!text.is_empty()).then_some(text)
}

/// Decodes a PDF text string: UTF-16 with a BOM, UTF-8, or the Latin-1 subset
/// of PDFDocEncoding. Some writers store an ASCII-looking title as UTF-16BE.
fn decode_pdf_text(bytes: &[u8]) -> String {
    let decoded = if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        let units: Vec<u16> = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_be_bytes(*pair))
            .collect();
        String::from_utf16_lossy(&units)
    } else if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        let units: Vec<u16> = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        match std::str::from_utf8(bytes) {
            Ok(text) => text.to_owned(),
            Err(_) => bytes.iter().map(|byte| char::from(*byte)).collect(),
        }
    };
    decoded.replace('\u{0}', "")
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

    #[test]
    fn decodes_utf16_pdf_strings() {
        let bytes = [
            0xFE, 0xFF, 0x00, b'A', 0x00, b'u', 0x00, b'r', 0x00, b'e', 0x00, b'a',
        ];
        assert_eq!(decode_pdf_text(&bytes), "Aurea");
        assert_eq!(decode_pdf_text(b"Plain"), "Plain");
    }
}
