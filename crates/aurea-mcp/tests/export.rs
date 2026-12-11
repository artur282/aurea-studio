use std::path::PathBuf;

use aurea_core::{Book, Id, ImportedChapter};
use aurea_mcp::{registry, ServerConfig};
use aurea_store::Store;
use serde_json::{json, Value};

fn fixture() -> (tempfile::TempDir, ServerConfig) {
    let directory = tempfile::tempdir().unwrap();
    let db_path = directory.path().join("library.db");
    let mut store = Store::open(&db_path).unwrap();
    let book = Book {
        id: Id::from("book-1"),
        title: "El libro".to_owned(),
        author: Some("Ana Perez".to_owned()),
        language: Some("es".to_owned()),
        cover_path: None,
        source_path: PathBuf::from("/library/source.epub"),
        source_hash: "hash-1".to_owned(),
        created_at: "2026-12-11T10:00:00.000Z".to_owned(),
        updated_at: "2026-12-11T10:00:00.000Z".to_owned(),
    };
    store
        .insert_book(
            &book,
            &[ImportedChapter {
                title: "Uno".to_owned(),
                paragraphs: vec!["Primera frase.".to_owned()],
            }],
            "es",
        )
        .unwrap();
    let config = ServerConfig {
        db_path,
        voices_dir: directory.path().join("voices"),
        output_dir: directory.path().join("output"),
        temp_dir: directory.path().join("temp"),
        bin_dir: directory.path().join("bin"),
    };
    (directory, config)
}

fn call(
    registry: &mcp_kit::ToolRegistry,
    name: &str,
    arguments: Value,
    allow_write: bool,
) -> Value {
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": {"name": name, "arguments": arguments},
    });
    mcp_kit::handle_message(registry, &request, allow_write, None).expect("response")["result"]
        .clone()
}

fn payload(result: &Value) -> Value {
    serde_json::from_str(result["content"][0]["text"].as_str().expect("text")).unwrap()
}

#[test]
fn export_to_device_copies_a_bundle() {
    let (directory, config) = fixture();
    let bundle = config.output_dir.join("el-libro");
    std::fs::create_dir_all(&bundle).unwrap();
    for (name, content) in [
        ("book.opus", b"opus".as_slice()),
        ("book.marks.json", b"{}".as_slice()),
        ("metadata.json", b"{}".as_slice()),
    ] {
        std::fs::write(bundle.join(name), content).unwrap();
    }
    let destination = directory.path().join("usb");
    let registry = registry(&config).unwrap();
    let denied = call(
        &registry,
        "export_to_device",
        json!({"book_id": "book-1", "destination": destination}),
        false,
    );
    assert_eq!(denied["isError"], true);
    let result = call(
        &registry,
        "export_to_device",
        json!({"book_id": "book-1", "destination": destination, "zip": true}),
        true,
    );
    assert_eq!(result["isError"], false, "{result}");
    let summary = payload(&result);
    assert_eq!(summary["files"].as_array().unwrap().len(), 3);
    assert!(destination.join("el-libro/book.opus").exists());
    assert!(destination.join("el-libro.zip").exists());
}
