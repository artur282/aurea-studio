use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;

use super::*;

fn catalog_entry(model: &[u8], config: &[u8], model_md5: &str) -> CatalogEntry {
    let mut hasher = Md5::new();
    hasher.update(config);
    let mut files = BTreeMap::new();
    files.insert(
        "voices/test.onnx".to_owned(),
        CatalogFile {
            size_bytes: model.len() as u64,
            md5_digest: model_md5.to_owned(),
        },
    );
    files.insert(
        "voices/test.onnx.json".to_owned(),
        CatalogFile {
            size_bytes: config.len() as u64,
            md5_digest: hex(&hasher.finalize()),
        },
    );
    CatalogEntry {
        key: "es_ES-test-low".to_owned(),
        name: "test".to_owned(),
        quality: "low".to_owned(),
        num_speakers: 1,
        aliases: Vec::new(),
        language: CatalogLanguage {
            code: "es_ES".to_owned(),
            family: "es".to_owned(),
            region: "ES".to_owned(),
            name_native: "Español".to_owned(),
            name_english: "Spanish".to_owned(),
        },
        files,
    }
}

fn serve(routes: Vec<(String, Vec<u8>)>) -> (String, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    listener.set_nonblocking(true).unwrap();
    let handle = thread::spawn(move || {
        let mut served = 0;
        let mut last_activity = std::time::Instant::now();
        while served < routes.len() && last_activity.elapsed() < std::time::Duration::from_secs(2) {
            let stream = match listener.accept() {
                Ok((stream, _)) => Some(stream),
                Err(ref error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(std::time::Duration::from_millis(10));
                    None
                }
                Err(_) => break,
            };
            let Some(mut stream) = stream else { continue };
            let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
            let mut buffer = [0_u8; 2048];
            let read = stream.read(&mut buffer).unwrap_or(0);
            let request = String::from_utf8_lossy(&buffer[..read]);
            let path = request
                .lines()
                .next()
                .and_then(|line| line.split_whitespace().nth(1))
                .unwrap_or("/")
                .trim_start_matches('/')
                .to_owned();
            let body = routes
                .iter()
                .find(|(name, _)| *name == path)
                .map(|(_, body)| body.clone())
                .unwrap_or_default();
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(header.as_bytes());
            let _ = stream.write_all(&body);
            served += 1;
            last_activity = std::time::Instant::now();
        }
    });
    (format!("http://{address}/"), handle)
}

#[test]
fn parses_and_searches_the_catalog() {
    let json = r#"{
        "es_ES-test-medium": {
            "key": "es_ES-test-medium", "name": "test", "quality": "medium", "num_speakers": 1,
            "language": {"code": "es_ES", "family": "es", "region": "ES", "name_native": "Español", "name_english": "Spanish"},
            "files": {"es/es_ES/test/medium/x.onnx": {"size_bytes": 10, "md5_digest": "aa"},
                      "es/es_ES/test/medium/x.onnx.json": {"size_bytes": 5, "md5_digest": "bb"}}
        },
        "en_US-amy-low": {
            "key": "en_US-amy-low", "name": "amy", "quality": "low", "num_speakers": 1,
            "language": {"code": "en_US", "family": "en", "region": "US", "name_native": "English", "name_english": "English"},
            "files": {"en/en_US/amy/low/x.onnx": {"size_bytes": 20, "md5_digest": "cc"},
                      "en/en_US/amy/low/x.onnx.json": {"size_bytes": 4, "md5_digest": "dd"}}
        }
    }"#;
    let catalog = VoiceCatalog::parse(json).unwrap();
    assert_eq!(catalog.entries.len(), 2);
    assert_eq!(catalog.search("sharvard").len(), 0);
    assert_eq!(catalog.search("spanish").len(), 1);
    assert_eq!(catalog.search("es_ES").len(), 1);
    let entry = catalog.get("es_ES-test-medium").unwrap();
    assert_eq!(entry.total_size(), 15);
    assert_eq!(
        CatalogEntry::download_url("es/es_ES/test/medium/x.onnx"),
        format!("{VOICE_BASE_URL}es/es_ES/test/medium/x.onnx")
    );
    let voices = catalog.voices();
    assert_eq!(voices[0].key, "en_US-amy-low");
}

#[test]
fn computes_md5_and_asset_urls() {
    let mut hasher = Md5::new();
    hasher.update(b"abc");
    assert_eq!(hex(&hasher.finalize()), "900150983cd24fb0d6963f7d28e17f72");
    assert_eq!(
        piper_asset_name("linux", "x86_64").unwrap(),
        "piper_linux_x86_64.tar.gz"
    );
    assert_eq!(
        piper_asset_name("macos", "aarch64").unwrap(),
        "piper_macos_aarch64.tar.gz"
    );
    assert_eq!(
        piper_asset_name("windows", "x86_64").unwrap(),
        "piper_windows_amd64.zip"
    );
    assert!(piper_asset_name("windows", "aarch64").is_err());
    assert!(piper_asset_url().unwrap().contains(PIPER_RELEASE));
}

#[test]
fn downloads_a_voice_into_a_staging_directory() {
    let model = b"model-bytes";
    let config = br#"{"audio":{"sample_rate":22050}}"#;
    let mut hasher = Md5::new();
    hasher.update(model);
    let entry = catalog_entry(model, config, &hex(&hasher.finalize()));
    let (base, server) = serve(vec![
        ("voices/test.onnx".to_owned(), model.to_vec()),
        ("voices/test.onnx.json".to_owned(), config.to_vec()),
    ]);
    let directory = tempfile::tempdir().unwrap();
    let info = download_voice_from(&base, directory.path(), &entry, &mut |_| {}).unwrap();
    server.join().unwrap();
    assert_eq!(info.id, "es_ES-test-low");
    assert_eq!(info.sample_rate, 22_050);
    assert!(directory.path().join("es_ES-test-low/test.onnx").is_file());
    assert!(!directory.path().join(".download-es_ES-test-low").exists());
}

#[test]
fn rejects_a_checksum_mismatch_and_leaves_no_voice() {
    let model = b"model-bytes";
    let config = b"{}";
    let entry = catalog_entry(model, config, "00000000000000000000000000000000");
    let (base, server) = serve(vec![
        ("voices/test.onnx".to_owned(), model.to_vec()),
        ("voices/test.onnx.json".to_owned(), config.to_vec()),
    ]);
    let directory = tempfile::tempdir().unwrap();
    let error = download_voice_from(&base, directory.path(), &entry, &mut |_| {}).unwrap_err();
    drop(server);
    assert!(matches!(error, CoreError::Network(_)));
    assert!(!directory.path().join("es_ES-test-low").exists());
}

#[test]
fn extracts_the_piper_archive() {
    let directory = tempfile::tempdir().unwrap();
    let archive_path = directory.path().join("piper.tar.gz");
    {
        let file = std::fs::File::create(&archive_path).unwrap();
        let encoder = flate2::write::GzEncoder::new(file, flate2::Compression::default());
        let mut builder = tar::Builder::new(encoder);
        let payload = b"#!/bin/sh\necho piper 1.2.0\n";
        let mut header = tar::Header::new_gnu();
        header.set_size(payload.len() as u64);
        header.set_mode(0o755);
        header.set_cksum();
        builder
            .append_data(&mut header, "piper/piper", &payload[..])
            .unwrap();
        builder.into_inner().unwrap().finish().unwrap();
    }
    let destination = directory.path().join("staging");
    std::fs::create_dir_all(&destination).unwrap();
    extract_piper_archive(&archive_path, &destination).unwrap();
    assert!(destination.join("piper/piper").is_file());
}

#[test]
fn extracts_a_windows_style_piper_zip() {
    use std::io::Write as _;

    let directory = tempfile::tempdir().unwrap();
    let archive_path = directory.path().join("piper.zip");
    {
        let file = std::fs::File::create(&archive_path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        writer.start_file("piper/piper.exe", options).unwrap();
        writer.write_all(b"MZ fake piper").unwrap();
        writer.finish().unwrap();
    }
    let destination = directory.path().join("staging");
    std::fs::create_dir_all(&destination).unwrap();
    extract_piper_archive(&archive_path, &destination).unwrap();
    assert!(destination.join("piper/piper.exe").is_file());
}

#[test]
fn fetches_the_public_catalog_when_enabled() {
    if std::env::var("AUREA_NETWORK_TESTS").ok().as_deref() != Some("1") {
        return;
    }
    let catalog = VoiceCatalog::fetch().unwrap();
    assert!(catalog.get("es_ES-sharvard-medium").is_some());
}

fn language_catalog() -> VoiceCatalog {
    let json = r#"{
        "es_ES-test-medium": {
            "key": "es_ES-test-medium", "name": "test", "quality": "medium", "num_speakers": 1,
            "language": {"code": "es_ES", "family": "es", "region": "ES", "name_native": "Español", "name_english": "Spanish"},
            "files": {"es/es_ES/test/medium/x.onnx": {"size_bytes": 10, "md5_digest": "aa"},
                      "es/es_ES/test/medium/x.onnx.json": {"size_bytes": 5, "md5_digest": "bb"}}
        },
        "es_MX-other-high": {
            "key": "es_MX-other-high", "name": "other", "quality": "high", "num_speakers": 1,
            "language": {"code": "es_MX", "family": "es", "region": "MX", "name_native": "Español", "name_english": "Spanish"},
            "files": {"es/es_MX/other/high/x.onnx": {"size_bytes": 10, "md5_digest": "aa"},
                      "es/es_MX/other/high/x.onnx.json": {"size_bytes": 5, "md5_digest": "bb"}}
        },
        "en_US-amy-low": {
            "key": "en_US-amy-low", "name": "amy", "quality": "low", "num_speakers": 1,
            "language": {"code": "en_US", "family": "en", "region": "US", "name_native": "English", "name_english": "English"},
            "files": {"en/en_US/amy/low/x.onnx": {"size_bytes": 20, "md5_digest": "cc"},
                      "en/en_US/amy/low/x.onnx.json": {"size_bytes": 4, "md5_digest": "dd"}}
        },
        "fr_FR-upmc-medium": {
            "key": "fr_FR-upmc-medium", "name": "upmc", "quality": "medium", "num_speakers": 1,
            "language": {"code": "fr_FR", "family": "fr", "region": "FR", "name_native": "Français", "name_english": "French"},
            "files": {"fr/fr_FR/upmc/medium/x.onnx": {"size_bytes": 30, "md5_digest": "ee"},
                      "fr/fr_FR/upmc/medium/x.onnx.json": {"size_bytes": 4, "md5_digest": "ff"}}
        }
    }"#;
    VoiceCatalog::parse(json).unwrap()
}

#[test]
fn lists_distinct_language_families_sorted_by_name() {
    let catalog = language_catalog();
    assert_eq!(
        catalog.languages(),
        vec![
            ("en".to_owned(), "English".to_owned()),
            ("fr".to_owned(), "French".to_owned()),
            ("es".to_owned(), "Spanish".to_owned()),
        ]
    );
}

#[test]
fn filters_the_catalog_by_language_family_or_code() {
    let catalog = language_catalog();
    let spanish = catalog.search_filtered("", Some("es"));
    assert_eq!(spanish.len(), 2);
    assert!(spanish
        .iter()
        .all(|entry| entry.language.family_key() == "es"));

    let exact = catalog.search_filtered("", Some("es_MX"));
    assert_eq!(exact.len(), 1);
    assert_eq!(exact[0].key, "es_MX-other-high");

    let combined = catalog.search_filtered("medium", Some("en"));
    assert!(combined.is_empty());
    let english = catalog.search_filtered("amy", Some("en"));
    assert_eq!(english.len(), 1);
    assert_eq!(english[0].key, "en_US-amy-low");

    assert_eq!(catalog.search_filtered("", Some("all")).len(), 4);
    assert_eq!(catalog.search_filtered("", None).len(), 4);
}

#[test]
fn preview_phrase_matches_the_language_family() {
    let spanish = CatalogLanguage {
        code: "es_MX".to_owned(),
        family: "es".to_owned(),
        region: "MX".to_owned(),
        name_native: String::new(),
        name_english: "Spanish".to_owned(),
    };
    assert!(preview_phrase(&spanish).starts_with("Hola"));
    let english = CatalogLanguage {
        code: "en_US".to_owned(),
        family: String::new(),
        region: "US".to_owned(),
        name_native: String::new(),
        name_english: String::new(),
    };
    assert!(preview_phrase(&english).starts_with("Hello"));
    let unknown = CatalogLanguage {
        code: "xx".to_owned(),
        family: "xx".to_owned(),
        region: String::new(),
        name_native: String::new(),
        name_english: String::new(),
    };
    assert_eq!(
        preview_phrase(&unknown),
        "Hello, this is a preview of my voice."
    );
}
