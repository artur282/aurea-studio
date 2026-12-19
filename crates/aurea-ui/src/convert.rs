//! Background conversion state for the desktop shell.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use aurea_core::{CoreError, Id};
use aurea_pipeline::{convert, ConvertRequest, Language, PipelinePaths, Progress, Workspace};

use crate::i18n::{t, tf};

/// Snapshot of a background conversion for rendering.
#[derive(Debug, Clone, Default)]
pub struct ConvertState {
    pub running: bool,
    pub cancelled: bool,
    pub fraction: f32,
    pub message: String,
    pub output_dir: Option<PathBuf>,
    pub outcome: Option<Result<ConvertOutcome, String>>,
}

/// Result of a finished background conversion.
#[derive(Debug, Clone)]
pub struct ConvertOutcome {
    pub duration_ms: i64,
    pub chapters: usize,
    pub output_dir: PathBuf,
}

/// Handle to a background conversion thread.
pub struct ConvertHandle {
    state: Arc<Mutex<ConvertState>>,
    cancel: Arc<AtomicBool>,
}

impl ConvertHandle {
    pub fn snapshot(&self) -> ConvertState {
        self.state
            .lock()
            .map(|state| state.clone())
            .unwrap_or_default()
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// Starts a conversion on a background thread with its own SQLite connection.
#[allow(clippy::too_many_arguments)]
pub fn start(
    workspace: Workspace,
    book_id: Id,
    voice: Option<String>,
    speed: f32,
    output_dir: PathBuf,
    keep_temp: bool,
    force: bool,
    background: Option<PathBuf>,
    background_volume: f32,
    lang: Language,
) -> ConvertHandle {
    let state = Arc::new(Mutex::new(ConvertState {
        running: true,
        message: t!(lang, "starting").to_owned(),
        ..ConvertState::default()
    }));
    let cancel = Arc::new(AtomicBool::new(false));
    let thread_state = Arc::clone(&state);
    let thread_cancel = Arc::clone(&cancel);
    let job = ConversionJob {
        book_id,
        voice,
        speed,
        output_dir,
        keep_temp,
        force,
        background,
        background_volume,
    };
    std::thread::spawn(move || {
        let result = run_conversion(&workspace, job, &thread_cancel, &thread_state, lang);
        if let Ok(mut state) = thread_state.lock() {
            state.running = false;
            match &result {
                Ok(outcome) => {
                    state.message = tf!(
                        lang,
                        "Done: {} chapters, {} min in {}",
                        outcome.chapters,
                        format!("{:.1}", outcome.duration_ms as f64 / 60_000.0),
                        outcome.output_dir.display()
                    );
                    state.fraction = 1.0;
                    state.outcome = Some(Ok(outcome.clone()));
                }
                Err((message, cancelled)) => {
                    state.cancelled = *cancelled;
                    state.message = if *cancelled {
                        t!(lang, "Paused").to_owned()
                    } else {
                        tf!(lang, "Failed: {}", message)
                    };
                    state.outcome = Some(Err(message.clone()));
                }
            }
        }
    });
    ConvertHandle { state, cancel }
}

struct ConversionJob {
    book_id: Id,
    voice: Option<String>,
    speed: f32,
    output_dir: PathBuf,
    keep_temp: bool,
    force: bool,
    background: Option<PathBuf>,
    background_volume: f32,
}

fn run_conversion(
    workspace: &Workspace,
    job: ConversionJob,
    cancel: &Arc<AtomicBool>,
    state: &Arc<Mutex<ConvertState>>,
    lang: Language,
) -> Result<ConvertOutcome, (String, bool)> {
    let mut store = workspace
        .open_store()
        .map_err(|error| (error.to_string(), false))?;
    let paths = PipelinePaths {
        voices_dir: workspace.voices_dir(),
        output_dir: workspace.output_dir(),
        temp_dir: workspace.temp_dir(),
        bin_dir: workspace.bin_dir(),
    };
    let request = ConvertRequest {
        book_id: job.book_id,
        voice: job.voice,
        speed: job.speed,
        output_dir: Some(job.output_dir),
        bitrate: None,
        keep_temp: job.keep_temp,
        force: job.force,
        cancel: Some(Arc::clone(cancel)),
        background: job.background,
        background_volume: job.background_volume,
    };
    let progress_state = Arc::clone(state);
    let mut on_progress = move |progress: Progress| {
        if let Ok(mut state) = progress_state.lock() {
            match progress {
                Progress::Started {
                    title,
                    voice,
                    output_dir,
                } => {
                    state.message = tf!(lang, "Converting {} with {}", title, voice);
                    state.fraction = 0.0;
                    state.output_dir = Some(output_dir);
                }
                Progress::Chapter {
                    position,
                    total,
                    title,
                    reused,
                    ..
                } => {
                    state.fraction = position as f32 / total.max(1) as f32;
                    let reused_suffix = if reused { t!(lang, " (reused)") } else { "" };
                    state.message = tf!(
                        lang,
                        "chapter {}/{}: {}{}",
                        position,
                        total,
                        title,
                        reused_suffix
                    );
                }
            }
        }
    };
    let summary = convert(&mut store, &paths, &request, &mut on_progress).map_err(|error| {
        if matches!(error, CoreError::Cancelled) {
            (t!(lang, "cancelled").to_owned(), true)
        } else {
            (error.to_string(), false)
        }
    })?;
    Ok(ConvertOutcome {
        duration_ms: summary.marks.duration_ms,
        chapters: summary.marks.chapters.len(),
        output_dir: summary.output_dir,
    })
}
