//! EPUB import for Aurea Studio.
//!
//! The importer reads the EPUB container, package document and spine, extracts
//! plain-text paragraphs in reading order and computes a stable content hash so
//! the library can detect duplicates. PDF import extracts the text layer page by
//! page; scanned PDFs without text are rejected with a clear error.

mod epub;
mod ocr;
mod pdf;
mod xhtml;
mod xml;

use std::path::Path;

use aurea_core::{CoreError, ImportedBook};
use sha2::{Digest, Sha256};

/// Import limits and metadata hints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportOptions {
    /// Maximum accepted source size in bytes.
    pub max_bytes: u64,
    /// Language to use when the file declares none.
    pub language_hint: Option<String>,
    /// Run OCR on PDF pages that have no text layer. Enabled by default.
    pub ocr: bool,
    /// Explicit Tesseract language code (for example `spa`).
    pub ocr_language: Option<String>,
    /// Rasterization resolution for OCR, in dots per inch.
    pub ocr_dpi: u32,
}

impl Default for ImportOptions {
    fn default() -> Self {
        Self {
            max_bytes: 512 * 1024 * 1024,
            language_hint: None,
            ocr: true,
            ocr_language: None,
            ocr_dpi: 200,
        }
    }
}

impl ImportOptions {
    pub fn with_max_bytes(max_bytes: u64) -> Self {
        Self {
            max_bytes,
            ..Self::default()
        }
    }

    /// Disables the OCR fallback and keeps the text-layer-only behaviour.
    pub fn without_ocr(mut self) -> Self {
        self.ocr = false;
        self
    }

    /// Sets the Tesseract language code used by the OCR fallback.
    pub fn with_ocr_language(mut self, language: impl Into<String>) -> Self {
        self.ocr_language = Some(language.into());
        self
    }

    /// Sets the rasterization resolution used by the OCR fallback.
    pub fn with_ocr_dpi(mut self, dpi: u32) -> Self {
        self.ocr_dpi = dpi;
        self
    }
}

/// Imports a book, dispatching on the file extension.
pub fn import(path: &Path) -> Result<ImportedBook, CoreError> {
    import_with(path, &ImportOptions::default())
}

/// Imports a book with explicit limits and hints.
pub fn import_with(path: &Path, options: &ImportOptions) -> Result<ImportedBook, CoreError> {
    let metadata = std::fs::metadata(path).map_err(|error| {
        CoreError::InvalidInput(format!("cannot open {}: {error}", path.display()))
    })?;
    if !metadata.is_file() {
        return Err(CoreError::InvalidInput(format!(
            "{} is not a file",
            path.display()
        )));
    }
    if metadata.len() > options.max_bytes {
        return Err(CoreError::InvalidInput(format!(
            "{} is larger than the {} MiB limit",
            path.display(),
            options.max_bytes / (1024 * 1024)
        )));
    }
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    match extension.as_str() {
        "epub" => epub::import(path, options),
        "pdf" => pdf::import(path, options),
        other => Err(CoreError::UnsupportedFormat(format!(
            "{other}: unsupported format (EPUB and PDF are the supported inputs)"
        ))),
    }
}

/// Imports an EPUB with default options.
pub fn import_epub(path: &Path) -> Result<ImportedBook, CoreError> {
    import(path)
}

/// SHA-256 of the whole file, lowercase hex.
pub fn content_hash(path: &Path) -> Result<String, CoreError> {
    let bytes = std::fs::read(path).map_err(|error| {
        CoreError::InvalidInput(format!("cannot read {}: {error}", path.display()))
    })?;
    Ok(sha256_hex(&bytes))
}

pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut output = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(output, "{byte:02x}");
    }
    output
}

pub(crate) fn normalize_page_text(text: &str) -> String {
    aurea_core::text::normalize_paragraph(text)
}

pub(crate) fn utf8(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    String::from_utf8_lossy(bytes).into_owned()
}
