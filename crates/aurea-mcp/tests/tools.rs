use std::path::{Path, PathBuf};

use aurea_core::{Book, Id, ImportedChapter};
use aurea_mcp::{registry, ServerConfig};
use aurea_store::Store;
use serde_json::{json, Value};

fn write_voice(root: &Path) {
    let voice = root.join("es_ES-sharvard-medium");
    std::fs::create_dir_all(&voice).unwrap();
    std::fs::write(voice.join("voice.onnx"), b"onnx").unwrap();
    std::fs::write(
        voice.join("voice.onnx.json"),
        r#"{"audio":{"sample_rate":22050}}"#,
    )
    .unwrap();
}

fn fixture() -> (tempfile::TempDir, ServerConfig) {
    let directory = tempfile::tempdir().unwrap();
    let db_path = directory.path().join("library.db");
    let voices_dir = directory.path().join("voices");
    write_voice(&voices_dir);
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
    let chapters = vec![ImportedChapter {
        title: "Uno".to_owned(),
        paragraphs: vec!["Primera frase. Segunda frase.".to_owned()],
    }];
    store.insert_book(&book, &chapters, "es").unwrap();
    let config = ServerConfig {
        db_path,
        voices_dir,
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
    let response =
        mcp_kit::handle_message(registry, &request, allow_write, None).expect("response");
    response["result"].clone()
}

fn payload(result: &Value) -> Value {
    let text = result["content"][0]["text"].as_str().expect("text content");
    serde_json::from_str(text).expect("json payload")
}

#[test]
fn initializes_and_lists_tools() {
    let (_directory, config) = fixture();
    let registry = registry(&config).unwrap();
    let init = mcp_kit::handle_message(
        &registry,
        &json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}}),
        false,
        None,
    )
    .unwrap();
    assert_eq!(init["result"]["serverInfo"]["name"], "aurea-studio");
    let listed = mcp_kit::handle_message(
        &registry,
        &json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
        false,
        None,
    )
    .unwrap();
    let names: Vec<&str> = listed["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        vec![
            "convert_book",
            "export_to_device",
            "job_status",
            "list_books",
            "list_voices"
        ]
    );
}

#[test]
fn lists_books_and_filters_by_language() {
    let (_directory, config) = fixture();
    let registry = registry(&config).unwrap();
    let result = call(&registry, "list_books", json!({}), false);
    assert_eq!(result["isError"], false);
    let books = payload(&result);
    assert_eq!(books["count"], 1);
    assert_eq!(books["books"][0]["title"], "El libro");
    assert_eq!(books["books"][0]["id"], "book-1");

    let filtered = call(&registry, "list_books", json!({"language": "fr"}), false);
    assert_eq!(payload(&filtered)["count"], 0);
    let filtered = call(&registry, "list_books", json!({"language": "es"}), false);
    assert_eq!(payload(&filtered)["count"], 1);
}

#[test]
fn lists_installed_voices() {
    let (_directory, config) = fixture();
    let registry = registry(&config).unwrap();
    let result = call(&registry, "list_voices", json!({}), false);
    assert_eq!(result["isError"], false);
    let voices = payload(&result);
    assert_eq!(voices["count"], 1);
    assert_eq!(voices["voices"][0]["id"], "es_ES-sharvard-medium");
    assert_eq!(voices["voices"][0]["sample_rate"], 22_050);
}

#[test]
fn job_status_requires_a_known_job() {
    let (_directory, config) = fixture();
    let registry = registry(&config).unwrap();
    let result = call(&registry, "job_status", json!({"job_id": "missing"}), false);
    assert_eq!(result["isError"], true);
    assert!(result["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("not found"));
}

#[test]
fn convert_book_is_guarded_by_allow_write() {
    let (_directory, config) = fixture();
    let registry = registry(&config).unwrap();
    let denied = call(
        &registry,
        "convert_book",
        json!({"book_id": "book-1"}),
        false,
    );
    assert_eq!(denied["isError"], true);
    assert!(denied["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("allow-write"));
}

#[test]
fn convert_book_reports_pipeline_failures() {
    let (_directory, config) = fixture();
    let registry = registry(&config).unwrap();
    let result = call(
        &registry,
        "convert_book",
        json!({"book_id": "book-1"}),
        true,
    );
    assert_eq!(result["isError"], true);
    let text = result["content"][0]["text"].as_str().unwrap();
    assert!(!text.is_empty());
}
