//! MCP stdio server exposing the Aurea Studio library.
//!
//! Read tools are always available. `convert_book` changes state and requires
//! `--allow-write`. The server is local and single-user: a conversion call runs
//! synchronously and other requests wait for it.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use aurea_core::{CoreError, Id};
use aurea_pipeline::{convert, ConvertRequest, PipelinePaths};
use aurea_store::Store;
use mcp_kit::{ToolRegistry, ToolSpec};
use serde_json::{json, Value};

/// Paths and database for the MCP server.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub db_path: PathBuf,
    pub voices_dir: PathBuf,
    pub output_dir: PathBuf,
    pub temp_dir: PathBuf,
    pub bin_dir: PathBuf,
}

impl ServerConfig {
    fn pipeline_paths(&self) -> PipelinePaths {
        PipelinePaths {
            voices_dir: self.voices_dir.clone(),
            output_dir: self.output_dir.clone(),
            temp_dir: self.temp_dir.clone(),
            bin_dir: self.bin_dir.clone(),
        }
    }
}

/// Builds the tool registry over a shared library connection.
pub fn registry(config: &ServerConfig) -> Result<ToolRegistry, CoreError> {
    let mut store = Store::open(&config.db_path)?;
    store.recover_interrupted_jobs()?;
    let store = Arc::new(Mutex::new(store));
    let mut registry = ToolRegistry::new("aurea-studio", env!("CARGO_PKG_VERSION"));

    let list_books = Arc::clone(&store);
    registry
        .register(
            ToolSpec::new(
                "list_books",
                "List books in the local Aurea Studio library, optionally filtered by language.",
                json!({
                    "type": "object",
                    "properties": {
                        "language": {"type": "string", "description": "Exact language code, for example es or en"}
                    }
                }),
            )
            .map_err(register_error)?,
            move |arguments| {
                let language = arguments.get("language").and_then(Value::as_str);
                let guard = list_books
                    .lock()
                    .map_err(|_| "library lock is poisoned".to_owned())?;
                let books = guard
                    .list_books()
                    .map_err(|error| error.to_string())?
                    .into_iter()
                    .filter(|book| {
                        language.is_none_or(|wanted| book.language.as_deref() == Some(wanted))
                    })
                    .collect::<Vec<_>>();
                Ok(json!({"count": books.len(), "books": books}))
            },
        )
        .map_err(register_error)?;

    let voices_dir = config.voices_dir.clone();
    registry
        .register(
            ToolSpec::new(
                "list_voices",
                "List installed local Piper voices, optionally filtered by language.",
                json!({
                    "type": "object",
                    "properties": {
                        "language": {"type": "string", "description": "Language code, for example es_ES"}
                    }
                }),
            )
            .map_err(register_error)?,
            move |arguments| {
                let language = arguments.get("language").and_then(Value::as_str);
                let voices = aurea_tts::list_voices(&voices_dir).map_err(|error| error.to_string())?;
                let voices = voices
                    .into_iter()
                    .filter(|voice| language.is_none_or(|wanted| voice.language == wanted))
                    .map(|voice| {
                        json!({
                            "id": voice.id,
                            "name": voice.name,
                            "language": voice.language,
                            "quality": voice.quality,
                            "sample_rate": voice.sample_rate,
                            "path": voice.path,
                        })
                    })
                    .collect::<Vec<_>>();
                Ok(json!({"count": voices.len(), "voices": voices}))
            },
        )
        .map_err(register_error)?;

    let job_store = Arc::clone(&store);
    registry
        .register(
            ToolSpec::new(
                "job_status",
                "Return one conversion job with its per-chapter state.",
                json!({
                    "type": "object",
                    "properties": {"job_id": {"type": "string"}},
                    "required": ["job_id"],
                }),
            )
            .map_err(register_error)?,
            move |arguments| {
                let job_id = arguments
                    .get("job_id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "job_id is required".to_owned())?;
                let guard = job_store
                    .lock()
                    .map_err(|_| "library lock is poisoned".to_owned())?;
                let job = guard
                    .get_job(&Id::from(job_id))
                    .map_err(|error| error.to_string())?
                    .ok_or_else(|| format!("job {job_id} not found"))?;
                let chapters = guard
                    .job_chapters(&job.id)
                    .map_err(|error| error.to_string())?;
                Ok(json!({"job": job, "chapters": chapters}))
            },
        )
        .map_err(register_error)?;

    let convert_store = Arc::clone(&store);
    let paths = config.pipeline_paths();
    registry
        .register(
            ToolSpec::new(
                "convert_book",
                "Convert a library book into Ogg/Opus plus sentence marks. Requires --allow-write; the call blocks until the conversion finishes or fails.",
                json!({
                    "type": "object",
                    "properties": {
                        "book_id": {"type": "string"},
                        "voice": {"type": "string"},
                        "speed": {"type": "number", "minimum": 0.1, "maximum": 3.0},
                        "output_dir": {"type": "string"},
                        "force": {"type": "boolean"},
                        "keep_temp": {"type": "boolean"}
                    },
                    "required": ["book_id"],
                }),
            )
            .map_err(register_error)?
            .write(),
            move |arguments| {
                let book_id = arguments
                    .get("book_id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "book_id is required".to_owned())?;
                let request = ConvertRequest {
                    book_id: Id::from(book_id),
                    voice: arguments.get("voice").and_then(Value::as_str).map(str::to_owned),
                    speed: arguments
                        .get("speed")
                        .and_then(Value::as_f64)
                        .unwrap_or(1.0) as f32,
                    output_dir: arguments
                        .get("output_dir")
                        .and_then(Value::as_str)
                        .map(PathBuf::from),
                    bitrate: None,
                    keep_temp: arguments
                        .get("keep_temp")
                        .and_then(Value::as_bool)
                        .unwrap_or(false),
                    force: arguments
                        .get("force")
                        .and_then(Value::as_bool)
                        .unwrap_or(false),
                    cancel: None,
                    background: None,
                    background_volume: aurea_pipeline::DEFAULT_BACKGROUND_VOLUME,
                };
                let mut guard = convert_store
                    .lock()
                    .map_err(|_| "library lock is poisoned".to_owned())?;
                let summary = convert(&mut guard, &paths, &request, &mut |_| {})
                    .map_err(|error| error.to_string())?;
                Ok(json!({
                    "job_id": summary.job.id,
                    "book_id": summary.job.book_id,
                    "voice": summary.voice_id,
                    "output_dir": summary.output_dir,
                    "opus": summary.output_dir.join("book.opus"),
                    "marks": summary.output_dir.join("book.marks.json"),
                    "duration_ms": summary.marks.duration_ms,
                    "chapters": summary.marks.chapters.len(),
                }))
            },
        )
        .map_err(register_error)?;
    let export_store = Arc::clone(&store);
    let export_output = config.output_dir.clone();
    registry
        .register(
            ToolSpec::new(
                "export_to_device",
                "Copy a converted bundle to a folder and optionally a zip for USB transfer. Requires --allow-write.",
                json!({
                    "type": "object",
                    "properties": {
                        "book_id": {"type": "string"},
                        "destination": {"type": "string", "description": "Folder that receives <book-slug>/ and <book-slug>.zip"},
                        "zip": {"type": "boolean", "description": "Also write <book-slug>.zip"},
                        "force": {"type": "boolean", "description": "Overwrite an existing export"}
                    },
                    "required": ["book_id", "destination"],
                }),
            )
            .map_err(register_error)?
            .write(),
            move |arguments| {
                let book_id = arguments
                    .get("book_id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "book_id is required".to_owned())?;
                let destination = arguments
                    .get("destination")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "destination is required".to_owned())?;
                let zip = arguments
                    .get("zip")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                let force = arguments
                    .get("force")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let guard = export_store
                    .lock()
                    .map_err(|_| "library lock is poisoned".to_owned())?;
                let summary = aurea_pipeline::export::export_to_folder(
                    &guard,
                    &export_output,
                    &Id::from(book_id),
                    std::path::Path::new(destination),
                    zip,
                    force,
                )
                .map_err(|error| error.to_string())?;
                Ok(json!({
                    "book_id": book_id,
                    "folder": summary.folder,
                    "zip": summary.zip,
                    "files": summary.files,
                    "bytes": summary.bytes,
                }))
            },
        )
        .map_err(register_error)?;
    Ok(registry)
}

/// Serves the MCP protocol over stdio until EOF.
pub fn serve(config: &ServerConfig, allow_write: bool) -> Result<(), CoreError> {
    let registry = registry(config)?;
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    mcp_kit::serve_stdio(
        &registry,
        stdin.lock(),
        &mut stdout.lock(),
        allow_write,
        Some("aurea-studio"),
    )
    .map_err(|error| CoreError::Io(format!("MCP stdio failed: {error}")))
}

/// Registers a tool, turning the kit error into a domain error.
fn register_error(message: String) -> CoreError {
    CoreError::InvalidInput(format!("cannot register MCP tool: {message}"))
}
