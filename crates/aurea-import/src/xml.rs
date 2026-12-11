use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

use aurea_core::CoreError;

/// Lenient reader used for real-world EPUB documents.
pub(super) fn reader(document: &str) -> Reader<&[u8]> {
    let mut reader = Reader::from_str(document);
    let config = reader.config_mut();
    config.allow_dangling_amp = true;
    config.allow_unmatched_ends = true;
    config.check_end_names = false;
    config.expand_empty_elements = true;
    reader
}

pub(super) fn attribute(element: &BytesStart<'_>, name: &str) -> Option<String> {
    for attribute in element.attributes().flatten() {
        if attribute.key.local_name().as_ref() == name {
            return Some(
                attribute
                    .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                    .map(|value| value.into_owned())
                    .unwrap_or_else(|_| attribute.value.to_string()),
            );
        }
    }
    None
}

pub(super) fn text_of(event: &Event<'_>) -> Option<String> {
    match event {
        Event::Text(text) => Some(text.xml10_content().into_owned()),
        Event::CData(data) => Some(data.clone().into_inner().into_owned()),
        Event::GeneralRef(reference) => Some(resolve_reference(reference.as_ref())),
        _ => None,
    }
}

fn resolve_reference(name: &str) -> String {
    if let Ok(Some(character)) = quick_xml::events::BytesRef::new(name).resolve_char_ref() {
        return character.to_string();
    }
    let decoded = match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        "mdash" => '—',
        "ndash" => '–',
        "hellip" => '…',
        "laquo" => '«',
        "raquo" => '»',
        "ldquo" => '“',
        "rdquo" => '”',
        "lsquo" => '‘',
        "rsquo" => '’',
        "aacute" => 'á',
        "eacute" => 'é',
        "iacute" => 'í',
        "oacute" => 'ó',
        "uacute" => 'ú',
        "ntilde" => 'ñ',
        "uuml" => 'ü',
        "times" => '×',
        "divide" => '÷',
        "deg" => '°',
        "copy" => '©',
        "reg" => '®',
        _ => return format!("&{name};"),
    };
    decoded.to_string()
}

/// Reads the first `rootfile` path from `META-INF/container.xml`.
pub(super) fn container_rootfile(document: &str) -> Result<String, CoreError> {
    let mut reader = reader(document);
    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) | Ok(Event::Empty(element)) => {
                if element.local_name().as_ref() == "rootfile" {
                    if let Some(path) = attribute(&element, "full-path") {
                        return Ok(path);
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(error) => {
                return Err(CoreError::Import(format!(
                    "invalid EPUB container: {error}"
                )))
            }
            _ => {}
        }
    }
    Err(CoreError::Import(
        "the EPUB container has no rootfile".to_owned(),
    ))
}

/// Cipher reference URIs declared in `META-INF/encryption.xml`.
pub(super) fn cipher_references(document: &str) -> Result<Vec<String>, CoreError> {
    let mut reader = reader(document);
    let mut references = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) | Ok(Event::Empty(element)) => {
                if element.local_name().as_ref() == "CipherReference" {
                    if let Some(uri) = attribute(&element, "URI") {
                        references.push(uri);
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(error) => {
                return Err(CoreError::Import(format!(
                    "invalid encryption.xml: {error}"
                )))
            }
            _ => {}
        }
    }
    Ok(references)
}

/// One manifest item of the package document.
#[derive(Debug, Clone, Default)]
pub(super) struct ManifestItem {
    pub id: String,
    pub href: String,
    pub media_type: String,
    pub properties: String,
}

/// The parts of the OPF package document the importer needs.
#[derive(Debug, Clone, Default)]
pub(super) struct Package {
    pub title: Option<String>,
    pub authors: Vec<String>,
    pub language: Option<String>,
    pub manifest: Vec<ManifestItem>,
    pub spine: Vec<String>,
    pub cover_id: Option<String>,
}

impl Package {
    pub fn item(&self, id: &str) -> Option<&ManifestItem> {
        self.manifest.iter().find(|item| item.id == id)
    }
}

/// Parses the OPF package document.
pub(super) fn package(document: &str) -> Result<Package, CoreError> {
    #[derive(PartialEq)]
    enum Section {
        None,
        Metadata,
        Manifest,
        Spine,
    }

    let mut package = Package::default();
    let mut section = Section::None;
    let mut field: Option<&'static str> = None;
    let mut buffer = String::new();
    let mut reader = reader(document);
    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) => {
                let name = element.local_name().as_ref().to_owned();
                match name.as_str() {
                    "metadata" => section = Section::Metadata,
                    "manifest" => section = Section::Manifest,
                    "spine" => section = Section::Spine,
                    "title" if section == Section::Metadata => {
                        field = Some("title");
                        buffer.clear();
                    }
                    "creator" if section == Section::Metadata => {
                        field = Some("creator");
                        buffer.clear();
                    }
                    "language" if section == Section::Metadata => {
                        field = Some("language");
                        buffer.clear();
                    }
                    "meta" if section == Section::Metadata => {
                        if attribute(&element, "name").as_deref() == Some("cover") {
                            package.cover_id = attribute(&element, "content");
                        }
                    }
                    "item" if section == Section::Manifest => {
                        package.manifest.push(ManifestItem {
                            id: attribute(&element, "id").unwrap_or_default(),
                            href: attribute(&element, "href").unwrap_or_default(),
                            media_type: attribute(&element, "media-type").unwrap_or_default(),
                            properties: attribute(&element, "properties").unwrap_or_default(),
                        });
                    }
                    "itemref" if section == Section::Spine => {
                        if let Some(idref) = attribute(&element, "idref") {
                            package.spine.push(idref);
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::End(element)) => {
                let name = element.local_name().as_ref().to_owned();
                match name.as_str() {
                    "metadata" | "manifest" | "spine" => section = Section::None,
                    "title" | "creator" | "language" => {
                        let value = buffer.trim().to_owned();
                        match field.take() {
                            Some("title") if !value.is_empty() => package.title = Some(value),
                            Some("creator") if !value.is_empty() => package.authors.push(value),
                            Some("language") if !value.is_empty() => package.language = Some(value),
                            _ => {}
                        }
                        buffer.clear();
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Ok(event) => {
                if field.is_some() {
                    if let Some(text) = text_of(&event) {
                        buffer.push_str(&text);
                    }
                }
            }
            Err(error) => {
                return Err(CoreError::Import(format!(
                    "invalid EPUB package document: {error}"
                )))
            }
        }
    }
    if package.manifest.is_empty() || package.spine.is_empty() {
        return Err(CoreError::Import(
            "the EPUB package document has no spine".to_owned(),
        ));
    }
    Ok(package)
}
