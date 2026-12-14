use std::path::PathBuf;

use aurea_core::{CoreError, Id};
use aurea_pipeline::{convert, ConvertRequest, PipelinePaths, Progress};
use serde_json::json;

use aurea_pipeline::Workspace;

/// Options for `aurea-studio convert`.
pub struct ConvertSettings {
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

/// Converts a book through the shared pipeline and prints progress.
pub fn run(
    workspace: &Workspace,
    book_id: &str,
    settings: ConvertSettings,
) -> Result<(), CoreError> {
    let mut store = workspace.open_store()?;
    let paths = PipelinePaths {
        voices_dir: workspace.voices_dir(),
        output_dir: workspace.output_dir(),
        temp_dir: workspace.temp_dir(),
        bin_dir: workspace.bin_dir(),
    };
    let request = ConvertRequest {
        book_id: Id::from(book_id),
        voice: settings.voice.clone(),
        speed: settings.speed,
        output_dir: settings.out.clone(),
        bitrate: settings.bitrate.clone(),
        keep_temp: settings.keep_temp,
        force: settings.force,
        cancel: None,
        background: settings.background.clone(),
        background_volume: settings.background_volume,
    };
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
                "Converting {} with {} -> {}",
                title,
                voice,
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
                    println!("chapter {position}/{total}: {title} (reused)");
                } else {
                    println!(
                        "chapter {position}/{total}: {title} ({:.1}s)",
                        duration_ms as f64 / 1000.0
                    );
                }
            }
        }
    };
    let summary = convert(&mut store, &paths, &request, &mut on_progress)?;

    if as_json {
        println!(
            "{}",
            json!({
                "status": "completed",
                "job_id": summary.job.id,
                "book_id": summary.job.book_id,
                "voice": summary.voice_id,
                "speed": summary.job.speed,
                "output_dir": summary.output_dir,
                "opus": summary.output_dir.join("book.opus"),
                "marks": summary.output_dir.join("book.marks.json"),
                "duration_ms": summary.marks.duration_ms,
                "chapters": summary.marks.chapters.len(),
            })
        );
    } else if !quiet {
        println!(
            "Done: {} chapters, {:.1} min of audio in {}",
            summary.marks.chapters.len(),
            summary.marks.duration_ms as f64 / 60_000.0,
            summary.output_dir.display()
        );
    }
    Ok(())
}
