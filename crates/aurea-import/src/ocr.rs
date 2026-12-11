//! OCR fallback for PDF pages without a text layer.
//!
//! Poppler renders the PDF pages to PNG files and Tesseract recognizes each
//! rendered page. Both tools are optional system dependencies; the importer
//! keeps using the PDF text layer whenever one is available.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use aurea_core::CoreError;
use tempfile::TempDir;

use super::ImportOptions;

/// Rendered pages and the temporary directory that owns them.
pub(super) struct RenderedPages {
    _directory: TempDir,
    images: Vec<PathBuf>,
}

impl RenderedPages {
    pub(super) fn image(&self, page_index: usize) -> Option<&Path> {
        self.images.get(page_index).map(PathBuf::as_path)
    }
}

/// Renders every PDF page to a PNG at the requested DPI.
pub(super) fn render_pages(pdf: &Path, dpi: u32) -> Result<RenderedPages, CoreError> {
    let directory = tempfile::Builder::new()
        .prefix("aurea-ocr-")
        .tempdir()
        .map_err(|error| CoreError::Io(format!("cannot create the OCR work directory: {error}")))?;
    let prefix = directory.path().join("page");
    let dpi = dpi.clamp(72, 600).to_string();
    let mut command = Command::new("pdftoppm");
    command
        .arg("-r")
        .arg(&dpi)
        .arg("-png")
        .arg(pdf)
        .arg(&prefix);
    let output = run_tool(
        &mut command,
        "pdftoppm",
        "install poppler-utils to import scanned PDFs",
    )?;
    if !output.status.success() {
        return Err(CoreError::Import(format!(
            "pdftoppm could not render {}: {}",
            pdf.display(),
            stderr(&output)
        )));
    }

    let mut images: Vec<(u32, PathBuf)> = std::fs::read_dir(directory.path())
        .map_err(|error| CoreError::Io(format!("cannot read the OCR work directory: {error}")))?
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            if path.extension().and_then(|value| value.to_str()) != Some("png") {
                return None;
            }
            let stem = path.file_stem()?.to_str()?;
            let number = stem.rsplit_once('-')?.1.parse::<u32>().ok()?;
            Some((number, path))
        })
        .collect();
    images.sort_by_key(|(number, _)| *number);
    if images.is_empty() {
        return Err(CoreError::Import(
            "pdftoppm rendered no pages for this PDF".to_owned(),
        ));
    }
    Ok(RenderedPages {
        _directory: directory,
        images: images.into_iter().map(|(_, path)| path).collect(),
    })
}

/// Recognizes one rendered page and returns its plain text.
pub(super) fn page_text(image: &Path, language: &str) -> Result<String, CoreError> {
    let mut command = Command::new("tesseract");
    command.arg(image).arg("stdout").arg("-l").arg(language);
    let output = run_tool(
        &mut command,
        "tesseract",
        "install tesseract-ocr and the language data (for example tesseract-ocr-spa)",
    )?;
    if !output.status.success() {
        let message = stderr(&output);
        let lower = message.to_ascii_lowercase();
        if lower.contains("failed loading language")
            || lower.contains("couldn't load any languages")
        {
            return Err(CoreError::MissingDependency(format!(
                "Tesseract language '{language}' is not installed; install the matching language package"
            )));
        }
        return Err(CoreError::Import(format!(
            "tesseract could not recognize {}: {message}",
            image.display()
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Picks the Tesseract language from the explicit option or the document hint.
pub(super) fn language_for(options: &ImportOptions) -> String {
    if let Some(language) = options.ocr_language.as_deref() {
        let language = language.trim();
        if !language.is_empty() {
            return language.to_owned();
        }
    }
    options
        .language_hint
        .as_deref()
        .and_then(map_language)
        .unwrap_or("eng")
        .to_owned()
}

/// Maps a BCP-47 language tag to the Tesseract language code.
fn map_language(tag: &str) -> Option<&'static str> {
    let primary = tag
        .split(['-', '_'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    match primary.as_str() {
        "ca" => Some("cat"),
        "de" => Some("deu"),
        "en" => Some("eng"),
        "es" => Some("spa"),
        "eu" => Some("eus"),
        "fr" => Some("fra"),
        "gl" => Some("glg"),
        "it" => Some("ita"),
        "nl" => Some("nld"),
        "pt" => Some("por"),
        "ru" => Some("rus"),
        _ => None,
    }
}

fn run_tool(command: &mut Command, binary: &str, install: &str) -> Result<Output, CoreError> {
    command.output().map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            CoreError::MissingDependency(format!(
                "{binary} is required for OCR imports but was not found on PATH; {install}"
            ))
        } else {
            CoreError::Io(format!("cannot run {binary}: {error}"))
        }
    })
}

fn stderr(output: &Output) -> String {
    let message = String::from_utf8_lossy(&output.stderr);
    let message = message.trim();
    if message.is_empty() {
        format!("exit status {}", output.status)
    } else {
        message.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_language_tags_to_tesseract_codes() {
        assert_eq!(map_language("es"), Some("spa"));
        assert_eq!(map_language("es-ES"), Some("spa"));
        assert_eq!(map_language("en_US"), Some("eng"));
        assert_eq!(map_language("fr"), Some("fra"));
        assert_eq!(map_language("xx"), None);
    }

    #[test]
    fn explicit_language_wins_and_unknown_hints_fall_back_to_english() {
        let explicit = ImportOptions {
            language_hint: Some("es".to_owned()),
            ocr_language: Some("por".to_owned()),
            ..ImportOptions::default()
        };
        assert_eq!(language_for(&explicit), "por");

        let hinted = ImportOptions {
            language_hint: Some("es-ES".to_owned()),
            ..ImportOptions::default()
        };
        assert_eq!(language_for(&hinted), "spa");

        let unknown = ImportOptions {
            language_hint: Some("xx".to_owned()),
            ..ImportOptions::default()
        };
        assert_eq!(language_for(&unknown), "eng");
    }
}
