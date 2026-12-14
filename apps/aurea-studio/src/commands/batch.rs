use std::path::{Path, PathBuf};

use aurea_core::{now_rfc3339, CoreError, JobStatus};
use aurea_pipeline::{convert, ConvertRequest, PipelinePaths, Progress, Workspace};
use serde_json::json;

/// Options for `aurea-studio batch`.
pub struct BatchSettings {
    pub language: Option<String>,
    pub voice: Option<String>,
    pub speed: f32,
    pub out: Option<PathBuf>,
    pub bitrate: Option<String>,
    pub keep_temp: bool,
    pub force: bool,
    pub background: Option<PathBuf>,
    pub background_volume: f32,
    pub json: bool,
    pub quiet: bool,
}

struct BatchResult {
    book_id: String,
    title: String,
    status: &'static str,
    output_dir: PathBuf,
    duration_ms: Option<i64>,
    error: Option<String>,
}

/// Converts every selected book, continuing after individual failures.
pub fn run(workspace: &Workspace, settings: BatchSettings) -> Result<(), CoreError> {
    if !settings.speed.is_finite() || settings.speed <= 0.0 {
        return Err(CoreError::InvalidInput(
            "speed must be a positive number".to_owned(),
        ));
    }
    let mut store = workspace.open_store()?;
    let mut books = store.list_books()?;
    if let Some(language) = settings.language.as_deref() {
        books.retain(|book| {
            book.language.as_deref().is_some_and(|value| {
                value == language || value.starts_with(&format!("{language}-"))
            })
        });
    }
    if books.is_empty() {
        if settings.json {
            println!(
                "{}",
                json!({"status": "batch_completed", "total": 0, "completed": 0, "skipped": 0, "failed": 0})
            );
        } else if !settings.quiet {
            println!("No books matched the batch selection.");
        }
        return Ok(());
    }

    let paths = PipelinePaths {
        voices_dir: workspace.voices_dir(),
        output_dir: workspace.output_dir(),
        temp_dir: workspace.temp_dir(),
        bin_dir: workspace.bin_dir(),
    };
    let total = books.len();
    let mut results = Vec::with_capacity(total);
    for book in books {
        let output_dir = batch_output_dir(workspace, &book.title, settings.out.as_deref());
        let resumable = store.list_jobs_for_book(&book.id)?.iter().any(|job| {
            job.output_dir == output_dir
                && matches!(job.status, JobStatus::Queued | JobStatus::Paused)
        });
        let has_bundle =
            output_dir.join("book.opus").exists() || output_dir.join("book.marks.json").exists();
        if has_bundle && !settings.force && !resumable {
            results.push(BatchResult {
                book_id: book.id.to_string(),
                title: book.title.clone(),
                status: "skipped",
                output_dir,
                duration_ms: None,
                error: None,
            });
            continue;
        }

        let request = ConvertRequest {
            book_id: book.id.clone(),
            voice: settings.voice.clone(),
            speed: settings.speed,
            output_dir: Some(output_dir.clone()),
            bitrate: settings.bitrate.clone(),
            keep_temp: settings.keep_temp,
            force: settings.force,
            cancel: None,
            background: settings.background.clone(),
            background_volume: settings.background_volume,
        };
        let title = book.title.clone();
        let as_json = settings.json;
        let quiet = settings.quiet;
        let mut on_progress = |progress: Progress| {
            if quiet || as_json {
                return;
            }
            match progress {
                Progress::Started {
                    title,
                    voice,
                    output_dir,
                } => println!(
                    "[{title}] converting with {voice} -> {}",
                    output_dir.display()
                ),
                Progress::Chapter {
                    position,
                    total,
                    title,
                    duration_ms,
                    reused,
                } => {
                    if reused {
                        println!("[{title}] chapter {position}/{total} (reused)");
                    } else {
                        println!(
                            "[{title}] chapter {position}/{total} ({:.1}s)",
                            duration_ms as f64 / 1000.0
                        );
                    }
                }
            }
        };
        match convert(&mut store, &paths, &request, &mut on_progress) {
            Ok(summary) => results.push(BatchResult {
                book_id: book.id.to_string(),
                title,
                status: "completed",
                output_dir: summary.output_dir,
                duration_ms: Some(summary.marks.duration_ms),
                error: None,
            }),
            Err(error) => results.push(BatchResult {
                book_id: book.id.to_string(),
                title,
                status: "failed",
                output_dir,
                duration_ms: None,
                error: Some(error.to_string()),
            }),
        }
    }

    let completed = results
        .iter()
        .filter(|result| result.status == "completed")
        .count();
    let skipped = results
        .iter()
        .filter(|result| result.status == "skipped")
        .count();
    let failed = results
        .iter()
        .filter(|result| result.status == "failed")
        .count();
    if settings.json {
        for result in &results {
            let mut value = json!({
                "book_id": result.book_id,
                "title": result.title,
                "status": result.status,
                "output_dir": result.output_dir,
            });
            if let Some(duration_ms) = result.duration_ms {
                value["duration_ms"] = json!(duration_ms);
            }
            if let Some(error) = &result.error {
                value["error"] = json!(error);
            }
            println!("{value}");
        }
        println!(
            "{}",
            json!({
                "status": "batch_completed",
                "total": total,
                "completed": completed,
                "skipped": skipped,
                "failed": failed,
                "finished_at": now_rfc3339(),
            })
        );
    } else if !settings.quiet {
        for result in &results {
            match result.status {
                "completed" => println!(
                    "Done: {} ({}) -> {}",
                    result.title,
                    result.book_id,
                    result.output_dir.display()
                ),
                "skipped" => println!("Skipped: {} (bundle already exists)", result.title),
                _ => println!(
                    "Failed: {}: {}",
                    result.title,
                    result.error.as_deref().unwrap_or("unknown error")
                ),
            }
        }
        println!("Batch: {completed} completed, {skipped} skipped, {failed} failed.");
    }
    if failed > 0 {
        return Err(CoreError::Import(format!(
            "{failed} of {total} books failed; fix the errors above and run batch again to resume"
        )));
    }
    Ok(())
}

fn batch_output_dir(workspace: &Workspace, title: &str, out: Option<&Path>) -> PathBuf {
    let root = out
        .map(Path::to_path_buf)
        .unwrap_or_else(|| workspace.output_dir());
    root.join(aurea_core::text::slugify(title))
}
