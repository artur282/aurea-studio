use std::collections::HashSet;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use aurea_core::{CoreError, Cover, ImportedBook, ImportedChapter};
use zip::result::ZipError;
use zip::ZipArchive;

use super::xml::{self, Package};
use super::{sha256_hex, utf8, xhtml, ImportOptions};

type Archive = ZipArchive<Cursor<Vec<u8>>>;

pub(super) fn import(path: &Path, options: &ImportOptions) -> Result<ImportedBook, CoreError> {
    let bytes = std::fs::read(path).map_err(|error| {
        CoreError::InvalidInput(format!("cannot read {}: {error}", path.display()))
    })?;
    let source_hash = sha256_hex(&bytes);
    let source_path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let mut archive = ZipArchive::new(Cursor::new(bytes))
        .map_err(|error| CoreError::Import(format!("invalid EPUB archive: {error}")))?;

    let container = read_text(&mut archive, "META-INF/container.xml")?
        .ok_or_else(|| CoreError::Import("the EPUB has no META-INF/container.xml".to_owned()))?;
    let opf_path = normalize_path(&xml::container_rootfile(&container)?);
    let package_document = read_text(&mut archive, &opf_path)?.ok_or_else(|| {
        CoreError::Import(format!("the EPUB package document {opf_path} is missing"))
    })?;
    let package = xml::package(&package_document)?;
    let base = opf_directory(&opf_path);

    reject_drm(&mut archive, &package, &opf_path, &base)?;

    let fallback_title = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("Untitled")
        .to_owned();
    let title = package.title.clone().unwrap_or(fallback_title);
    let author = if package.authors.is_empty() {
        None
    } else {
        Some(package.authors.join(", "))
    };
    let language = package
        .language
        .clone()
        .or_else(|| options.language_hint.clone());

    let cover = read_cover(&mut archive, &package, &base);

    let mut chapters = Vec::new();
    for (position, idref) in package.spine.iter().enumerate() {
        let Some(item) = package.item(idref) else {
            continue;
        };
        if !is_html(&item.media_type) {
            continue;
        }
        let chapter_path = resolve_href(&base, &item.href);
        let Some(document) = read_text(&mut archive, &chapter_path)? else {
            continue;
        };
        let extracted = xhtml::extract(&document);
        if extracted.paragraphs.is_empty() {
            continue;
        }
        let chapter_title = extracted
            .title
            .filter(|title| !title.is_empty())
            .unwrap_or_else(|| format!("Chapter {}", position + 1));
        chapters.push(ImportedChapter {
            title: chapter_title,
            paragraphs: extracted.paragraphs,
        });
    }
    if chapters.is_empty() {
        return Err(CoreError::Import(
            "the EPUB contains no readable chapters".to_owned(),
        ));
    }

    Ok(ImportedBook {
        title,
        author,
        language,
        source_path,
        source_hash,
        cover,
        chapters,
    })
}

fn reject_drm(
    archive: &mut Archive,
    package: &Package,
    opf_path: &str,
    base: &str,
) -> Result<(), CoreError> {
    let Some(encryption) = read_text(archive, "META-INF/encryption.xml")? else {
        return Ok(());
    };
    let references = xml::cipher_references(&encryption)?;
    if references.is_empty() {
        return Ok(());
    }
    let mut protected = HashSet::new();
    protected.insert(normalize_path(opf_path));
    for item in &package.manifest {
        if is_html(&item.media_type) {
            protected.insert(resolve_href(base, &item.href));
        }
    }
    for reference in references {
        let cleaned = normalize_path(&percent_decode(strip_fragment(&reference)));
        if protected.contains(&cleaned) {
            return Err(CoreError::Encrypted(
                "this book is encrypted or DRM-protected; Aurea Studio imports only unprotected EPUB files"
                    .to_owned(),
            ));
        }
    }
    Ok(())
}

fn read_cover(archive: &mut Archive, package: &Package, base: &str) -> Option<Cover> {
    let item = package
        .cover_id
        .as_deref()
        .and_then(|id| package.item(id))
        .or_else(|| {
            package.manifest.iter().find(|item| {
                item.properties
                    .split_whitespace()
                    .any(|value| value == "cover-image")
            })
        })?;
    let path = resolve_href(base, &item.href);
    let data = read_optional(archive, &path).ok()??;
    let extension = image_extension(&item.media_type, &item.href);
    Some(Cover { data, extension })
}

fn image_extension(media_type: &str, href: &str) -> String {
    match media_type {
        "image/jpeg" => "jpg".to_owned(),
        "image/png" => "png".to_owned(),
        "image/gif" => "gif".to_owned(),
        "image/webp" => "webp".to_owned(),
        _ => Path::new(href)
            .extension()
            .and_then(|extension| extension.to_str())
            .map(|extension| extension.to_ascii_lowercase())
            .filter(|extension| {
                matches!(extension.as_str(), "jpg" | "jpeg" | "png" | "gif" | "webp")
            })
            .map(|extension| {
                if extension == "jpeg" {
                    "jpg".to_owned()
                } else {
                    extension
                }
            })
            .unwrap_or_else(|| "jpg".to_owned()),
    }
}

fn read_text(archive: &mut Archive, name: &str) -> Result<Option<String>, CoreError> {
    Ok(read_optional(archive, name)?.map(|bytes| utf8(&bytes)))
}

fn read_optional(archive: &mut Archive, name: &str) -> Result<Option<Vec<u8>>, CoreError> {
    let mut file = match archive.by_name(name) {
        Ok(file) => file,
        Err(ZipError::FileNotFound) => return Ok(None),
        Err(error) => {
            return Err(CoreError::Import(format!(
                "cannot read {name} from the EPUB: {error}"
            )))
        }
    };
    let mut buffer = Vec::new();
    file.read_to_end(&mut buffer)
        .map_err(|error| CoreError::Import(format!("cannot read {name}: {error}")))?;
    Ok(Some(buffer))
}

fn is_html(media_type: &str) -> bool {
    let media_type = media_type.to_ascii_lowercase();
    media_type.contains("xhtml") || media_type.contains("html")
}

fn opf_directory(opf_path: &str) -> String {
    match opf_path.rsplit_once('/') {
        Some((directory, _)) => directory.to_owned(),
        None => String::new(),
    }
}

fn strip_fragment(href: &str) -> &str {
    href.split(['#', '?']).next().unwrap_or(href)
}

fn resolve_href(base: &str, href: &str) -> String {
    let href = percent_decode(strip_fragment(href));
    let href = href.trim_start_matches('/');
    let joined = if base.is_empty() {
        href.to_owned()
    } else {
        format!("{base}/{href}")
    };
    normalize_path(&joined)
}

fn normalize_path(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut output = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hex = &input[index + 1..index + 3];
            if let Ok(value) = u8::from_str_radix(hex, 16) {
                output.push(value);
                index += 3;
                continue;
            }
        }
        output.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&output).into_owned()
}

/// Only used by tests and future diagnostics.
#[allow(dead_code)]
fn chapter_source(path: &Path) -> PathBuf {
    path.to_path_buf()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_relative_hrefs_and_parent_segments() {
        assert_eq!(
            resolve_href("OEBPS/text", "ch1.xhtml"),
            "OEBPS/text/ch1.xhtml"
        );
        assert_eq!(
            resolve_href("OEBPS/text", "../images/c.jpg"),
            "OEBPS/images/c.jpg"
        );
        assert_eq!(resolve_href("", "chapter%201.xhtml"), "chapter 1.xhtml");
        assert_eq!(resolve_href("OEBPS", "./a.xhtml#frag"), "OEBPS/a.xhtml");
    }

    #[test]
    fn detects_html_media_types() {
        assert!(is_html("application/xhtml+xml"));
        assert!(is_html("text/html"));
        assert!(!is_html("image/jpeg"));
    }

    #[test]
    fn reads_image_extensions() {
        assert_eq!(image_extension("image/jpeg", "x"), "jpg");
        assert_eq!(image_extension("image/png", "x"), "png");
        assert_eq!(image_extension("", "cover.webp"), "webp");
        assert_eq!(image_extension("", "cover.unknown"), "jpg");
    }
}
