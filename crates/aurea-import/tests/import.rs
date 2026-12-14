use std::io::Write;
use std::path::{Path, PathBuf};

use aurea_core::CoreError;
use aurea_import::{content_hash, import, import_with, ImportOptions};
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Document, Object, Stream};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

struct Chapter {
    href: &'static str,
    title: &'static str,
    body: &'static str,
}

fn opf(
    title: &str,
    author: &str,
    language: &str,
    chapters: &[Chapter],
    cover: Option<(&str, &str)>,
) -> String {
    let mut manifest = String::new();
    let mut spine = String::new();
    for (index, chapter) in chapters.iter().enumerate() {
        manifest.push_str(&format!(
            r#"<item id="c{index}" href="{}" media-type="application/xhtml+xml"/>"#,
            chapter.href
        ));
        spine.push_str(&format!(r#"<itemref idref="c{index}"/>"#));
    }
    let cover_meta = match cover {
        Some((_, id)) => format!(r#"<meta name="cover" content="{id}"/>"#),
        None => String::new(),
    };
    let cover_item = match cover {
        Some((href, id)) => format!(r#"<item id="{id}" href="{href}" media-type="image/jpeg"/>"#),
        None => String::new(),
    };
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
<dc:title>{title}</dc:title>
<dc:creator>{author}</dc:creator>
<dc:language>{language}</dc:language>
{cover_meta}
</metadata>
<manifest>{manifest}{cover_item}</manifest>
<spine>{spine}</spine>
</package>"#
    )
}

struct Fixture<'a> {
    name: &'a str,
    opf_path: &'a str,
    opf: String,
    entries: Vec<(String, Vec<u8>)>,
}

impl<'a> Fixture<'a> {
    fn new(name: &'a str, opf: String) -> Self {
        Self {
            name,
            opf_path: "OEBPS/content.opf",
            opf,
            entries: Vec::new(),
        }
    }

    fn entry(mut self, name: &str, bytes: impl Into<Vec<u8>>) -> Self {
        self.entries.push((name.to_owned(), bytes.into()));
        self
    }

    fn chapter(mut self, chapter: &Chapter) -> Self {
        self.entries.push((
            format!("OEBPS/{}", chapter.href),
            xhtml(chapter.title, chapter.body).into_bytes(),
        ));
        self
    }

    fn write(&self, directory: &Path) -> PathBuf {
        let path = directory.join(format!("{}.epub", self.name));
        let file = std::fs::File::create(&path).unwrap();
        let mut writer = ZipWriter::new(file);
        let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        writer.start_file("mimetype", stored).unwrap();
        writer.write_all(b"application/epub+zip").unwrap();
        writer
            .start_file("META-INF/container.xml", deflated)
            .unwrap();
        writer
            .write_all(container_xml(self.opf_path).as_bytes())
            .unwrap();
        writer.start_file(self.opf_path, deflated).unwrap();
        writer.write_all(self.opf.as_bytes()).unwrap();
        for (name, bytes) in &self.entries {
            writer.start_file(name.clone(), deflated).unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap();
        path
    }
}

fn container_xml(opf_path: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
<rootfiles><rootfile full-path="{opf_path}" media-type="application/oebps-package+xml"/></rootfiles>
</container>"#
    )
}

fn xhtml(title: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml"><head><title>{title}</title><style>.x{{}}</style></head>
<body>{body}<script>alert('x')</script></body></html>"#
    )
}

fn chapters() -> Vec<Chapter> {
    vec![
        Chapter {
            href: "text/ch1.xhtml",
            title: "Capítulo uno",
            body: "<h1>Capítulo uno</h1><p>Hola&nbsp;mundo &amp; adiós.</p><p>Segunda <b>frase</b>.</p>",
        },
        Chapter {
            href: "text/ch2.xhtml",
            title: "Dos",
            body: "<p>Sin encabezado.</p>",
        },
    ]
}

#[test]
fn imports_metadata_spine_order_text_and_cover() {
    let directory = tempfile::tempdir().unwrap();
    let chapters = chapters();
    let fixture = Fixture::new(
        "book",
        opf(
            "El libro",
            "Ana Pérez",
            "es",
            &chapters,
            Some(("images/cover.jpg", "cover-img")),
        ),
    )
    .chapter(&chapters[1])
    .chapter(&chapters[0])
    .entry("OEBPS/images/cover.jpg", b"\xFF\xD8\xFF\xE0cover".to_vec());
    let path = fixture.write(directory.path());

    let book = import(&path).unwrap();
    assert_eq!(book.title, "El libro");
    assert_eq!(book.author.as_deref(), Some("Ana Pérez"));
    assert_eq!(book.language.as_deref(), Some("es"));
    assert_eq!(book.source_hash, content_hash(&path).unwrap());
    assert_eq!(book.source_path, std::fs::canonicalize(&path).unwrap());
    assert_eq!(book.chapters.len(), 2);
    // Spine order wins over the fixture write order.
    assert_eq!(book.chapters[0].title, "Capítulo uno");
    assert_eq!(book.chapters[1].title, "Chapter 2");
    assert_eq!(
        book.chapters[0].paragraphs,
        vec!["Capítulo uno", "Hola mundo & adiós.", "Segunda frase."]
    );
    let cover = book.cover.unwrap();
    assert_eq!(cover.extension, "jpg");
    assert_eq!(cover.data, b"\xFF\xD8\xFF\xE0cover");
}

#[test]
fn reads_cover_from_properties_and_falls_back_to_file_stem() {
    let directory = tempfile::tempdir().unwrap();
    let chapters = chapters();
    let mut document = opf(
        "",
        "",
        "",
        &chapters,
        Some(("images/cover.png", "cover-img")),
    );
    document = document.replace(
        r#"<item id="cover-img" href="images/cover.png" media-type="image/jpeg"/>"#,
        r#"<item id="cover-img" href="images/cover.png" media-type="image/png" properties="cover-image"/>"#,
    );
    document = document.replace(r#"<meta name="cover" content="cover-img"/>"#, "");
    let fixture = Fixture::new("stem-name", document)
        .chapter(&chapters[0])
        .entry("OEBPS/images/cover.png", vec![0x89, b'P', b'N', b'G']);
    let book = import(&fixture.write(directory.path())).unwrap();
    assert_eq!(book.title, "stem-name");
    assert_eq!(book.author, None);
    let cover = book.cover.unwrap();
    assert_eq!(cover.extension, "png");
    assert_eq!(cover.data, vec![0x89, b'P', b'N', b'G']);
}

#[test]
fn rejects_drm_encrypted_content() {
    let directory = tempfile::tempdir().unwrap();
    let chapters = chapters();
    let encryption = r#"<?xml version="1.0"?>
<encryption xmlns="urn:oasis:names:tc:opendocument:xmlns:container"
            xmlns:enc="http://www.w3.org/2001/04/xmlenc#">
<enc:EncryptedData><enc:CipherData>
<enc:CipherReference URI="OEBPS/text/ch1.xhtml"/>
</enc:CipherData></enc:EncryptedData>
</encryption>"#;
    let fixture = Fixture::new("drm", opf("Book", "Author", "es", &chapters, None))
        .chapter(&chapters[0])
        .entry("META-INF/encryption.xml", encryption);
    let error = import(&fixture.write(directory.path())).unwrap_err();
    match error {
        CoreError::Encrypted(message) => assert!(message.contains("DRM")),
        other => panic!("expected Encrypted, got {other:?}"),
    }
}

#[test]
fn accepts_font_obfuscation() {
    let directory = tempfile::tempdir().unwrap();
    let chapters = chapters();
    let encryption = r#"<?xml version="1.0"?>
<encryption xmlns="urn:oasis:names:tc:opendocument:xmlns:container"
            xmlns:enc="http://www.w3.org/2001/04/xmlenc#">
<enc:EncryptedData><enc:CipherData>
<enc:CipherReference URI="OEBPS/fonts/body.otf"/>
</enc:CipherData></enc:EncryptedData>
</encryption>"#;
    let fixture = Fixture::new("font", opf("Book", "Author", "es", &chapters, None))
        .chapter(&chapters[0])
        .entry("META-INF/encryption.xml", encryption)
        .entry("OEBPS/fonts/body.otf", vec![0_u8; 4]);
    let book = import(&fixture.write(directory.path())).unwrap();
    assert_eq!(book.chapters.len(), 1);
}

#[test]
fn hashes_are_stable_and_content_sensitive() {
    let directory = tempfile::tempdir().unwrap();
    let chapters = chapters();
    let first = Fixture::new("one", opf("Book", "Author", "es", &chapters, None))
        .chapter(&chapters[0])
        .write(directory.path());
    let second = Fixture::new("two", opf("Book", "Author", "es", &chapters, None))
        .chapter(&chapters[0])
        .write(directory.path());
    let other = Fixture::new("three", opf("Other", "Author", "es", &chapters, None))
        .chapter(&chapters[0])
        .write(directory.path());
    let first_hash = content_hash(&first).unwrap();
    assert_eq!(first_hash.len(), 64);
    assert_eq!(first_hash, content_hash(&first).unwrap());
    let _ = second;
    assert_ne!(first_hash, content_hash(&other).unwrap());
    assert_eq!(import(&first).unwrap().source_hash, first_hash);
}

#[test]
fn enforces_the_size_limit() {
    let directory = tempfile::tempdir().unwrap();
    let chapters = chapters();
    let path = Fixture::new("big", opf("Book", "Author", "es", &chapters, None))
        .chapter(&chapters[0])
        .write(directory.path());
    let error = import_with(&path, &ImportOptions::with_max_bytes(10)).unwrap_err();
    match error {
        CoreError::InvalidInput(message) => assert!(message.contains("MiB")),
        other => panic!("expected InvalidInput, got {other:?}"),
    }
}

fn pdf_fixture(path: &Path) {
    let mut document = Document::with_version("1.5");
    let pages_id = document.new_object_id();
    let font_id = document.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Courier",
    });
    let resources_id = document.add_object(dictionary! {
        "Font" => dictionary! { "F1" => font_id },
    });
    let mut kids: Vec<Object> = Vec::new();
    for text in ["Hola mundo.", "Segunda pagina."] {
        let content = Content {
            operations: vec![
                Operation::new("BT", vec![]),
                Operation::new("Tf", vec!["F1".into(), 14.into()]),
                Operation::new("Td", vec![72.into(), 720.into()]),
                Operation::new("Tj", vec![Object::string_literal(text)]),
                Operation::new("ET", vec![]),
            ],
        };
        let content_id =
            document.add_object(Stream::new(dictionary! {}, content.encode().unwrap()));
        let page_id = document.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "Contents" => content_id,
        });
        kids.push(page_id.into());
    }
    let count = kids.len() as i64;
    document.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => kids,
            "Count" => count,
            "Resources" => resources_id,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        }),
    );
    let catalog_id = document.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    let info_id = document.add_object(dictionary! {
        "Title" => Object::string_literal("Libro PDF"),
        "Author" => Object::string_literal("Ana"),
    });
    document.trailer.set("Root", catalog_id);
    document.trailer.set("Info", info_id);
    document.compress();
    document.save(path).unwrap();
}

fn mixed_pdf_fixture(path: &Path) {
    let scanned = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/scanned.pdf");
    let mut document = Document::load(&scanned).unwrap();
    let catalog_id = document
        .trailer
        .get(b"Root")
        .unwrap()
        .as_reference()
        .unwrap();
    let pages_id = document
        .get_object(catalog_id)
        .unwrap()
        .as_dict()
        .unwrap()
        .get(b"Pages")
        .unwrap()
        .as_reference()
        .unwrap();
    let font_id = document.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Courier",
    });
    let resources_id = document.add_object(dictionary! {
        "Font" => dictionary! { "F1" => font_id },
    });
    let content = Content {
        operations: vec![
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec!["F1".into(), 14.into()]),
            Operation::new("Td", vec![72.into(), 720.into()]),
            Operation::new(
                "Tj",
                vec![Object::string_literal("Texto de la primera pagina.")],
            ),
            Operation::new("ET", vec![]),
        ],
    };
    let content_id = document.add_object(Stream::new(dictionary! {}, content.encode().unwrap()));
    let page_id = document.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "Contents" => content_id,
        "Resources" => resources_id,
        "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
    });
    let pages = document
        .get_object_mut(pages_id)
        .unwrap()
        .as_dict_mut()
        .unwrap();
    let count = {
        let kids = pages.get_mut(b"Kids").unwrap().as_array_mut().unwrap();
        kids.insert(0, page_id.into());
        kids.len() as i64
    };
    pages.set("Count", count);
    document.save(path).unwrap();
}

#[test]
fn imports_text_pdf_pages_as_chapters() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("book.pdf");
    pdf_fixture(&path);
    let imported = import(&path).unwrap();
    assert_eq!(imported.title, "Libro PDF");
    assert_eq!(imported.author.as_deref(), Some("Ana"));
    assert_eq!(imported.chapters.len(), 2);
    assert_eq!(imported.chapters[0].title, "Page 1");
    assert_eq!(imported.chapters[0].paragraphs, vec!["Hola mundo."]);
    assert_eq!(imported.chapters[1].paragraphs, vec!["Segunda pagina."]);
    assert_eq!(imported.source_hash.len(), 64);
}

#[test]
fn rejects_scanned_pdf_when_ocr_is_disabled() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/scanned.pdf");
    let error = import_with(&path, &ImportOptions::default().without_ocr()).unwrap_err();
    match error {
        CoreError::UnsupportedFormat(message) => assert!(message.contains("OCR")),
        other => panic!("expected UnsupportedFormat, got {other:?}"),
    }
}

#[test]
fn imports_scanned_pdf_with_ocr() {
    if std::env::var("AUREA_OCR_TESTS").ok().as_deref() != Some("1") {
        eprintln!("skipping OCR test; set AUREA_OCR_TESTS=1 with tesseract and pdftoppm installed");
        return;
    }
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/scanned.pdf");
    let options = ImportOptions::default().with_ocr_language("eng");
    let imported = import_with(&path, &options).unwrap();
    assert!(!imported.chapters.is_empty());
    let text = imported
        .chapters
        .iter()
        .flat_map(|chapter| chapter.paragraphs.iter())
        .cloned()
        .collect::<Vec<_>>()
        .join(" ");
    let upper = text.to_ascii_uppercase();
    assert!(upper.contains("AUREA STUDIO OCR"), "OCR text: {text}");
    assert!(upper.contains("SCANNED PDF"));
}

#[test]
fn keeps_text_page_of_mixed_pdf_when_ocr_is_disabled() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("mixed.pdf");
    mixed_pdf_fixture(&path);

    let imported = import_with(&path, &ImportOptions::default().without_ocr()).unwrap();
    assert_eq!(imported.chapters.len(), 1);
    assert_eq!(imported.chapters[0].title, "Page 1");
    assert_eq!(
        imported.chapters[0].paragraphs,
        vec!["Texto de la primera pagina."]
    );
}

#[test]
fn imports_text_and_ocr_pages_of_mixed_pdf() {
    if std::env::var("AUREA_OCR_TESTS").ok().as_deref() != Some("1") {
        eprintln!(
            "skipping mixed-PDF OCR test; set AUREA_OCR_TESTS=1 with tesseract and pdftoppm installed"
        );
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("mixed.pdf");
    mixed_pdf_fixture(&path);

    let options = ImportOptions::default().with_ocr_language("eng");
    let imported = import_with(&path, &options).unwrap();
    assert_eq!(imported.chapters.len(), 2);
    assert_eq!(imported.chapters[0].title, "Page 1");
    assert_eq!(
        imported.chapters[0].paragraphs,
        vec!["Texto de la primera pagina."]
    );
    assert_eq!(imported.chapters[1].title, "Page 2");
    let text = imported.chapters[1].paragraphs.to_vec().join(" ");
    let upper = text.to_ascii_uppercase();
    assert!(upper.contains("AUREA STUDIO OCR"), "OCR text: {text}");
    assert!(upper.contains("SCANNED PDF"));
}

#[test]
fn rejects_unsupported_formats_and_missing_files() {
    let directory = tempfile::tempdir().unwrap();
    let pdf = directory.path().join("book.pdf");
    std::fs::write(&pdf, b"%PDF-1.7").unwrap();
    assert!(matches!(import(&pdf).unwrap_err(), CoreError::Import(_)));

    let text = directory.path().join("book.txt");
    std::fs::write(&text, b"hola").unwrap();
    assert!(matches!(
        import(&text).unwrap_err(),
        CoreError::UnsupportedFormat(_)
    ));

    assert!(matches!(
        import(&directory.path().join("missing.epub")).unwrap_err(),
        CoreError::InvalidInput(_)
    ));
}

#[test]
fn reports_a_malformed_archive_without_panicking() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("broken.epub");
    std::fs::write(&path, b"this is not a zip file").unwrap();
    assert!(matches!(import(&path).unwrap_err(), CoreError::Import(_)));
}

#[test]
fn reports_a_missing_spine() {
    let directory = tempfile::tempdir().unwrap();
    let document = r#"<?xml version="1.0"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Empty</dc:title></metadata>
<manifest><item id="c1" href="a.xhtml" media-type="application/xhtml+xml"/></manifest>
<spine></spine></package>"#;
    let path = Fixture::new("empty", document.to_owned()).write(directory.path());
    assert!(matches!(import(&path).unwrap_err(), CoreError::Import(_)));
}
