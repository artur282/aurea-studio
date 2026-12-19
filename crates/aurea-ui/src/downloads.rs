//! Background catalog, voice download and Piper runtime tasks.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use aurea_core::{CoreError, Id};
use aurea_pipeline::android::export_android_sidecars;
use aurea_pipeline::audiobook::{export_audiobook, AudioFormat, AudiobookSummary};
use aurea_pipeline::export::{bundle_dir, export_to_folder, ExportSummary};
use aurea_pipeline::update::{self, UpdateInfo, UpdateProgress};
use aurea_pipeline::waveform::{load_or_build, Waveform, DEFAULT_BUCKETS};
use aurea_pipeline::{record_voice, Workspace};
use aurea_tts::{inspect_voice, PiperSynthesizer, PiperVoice, Synthesizer, VoiceInfo};
use aurea_voices::{preview_phrase, CatalogEntry, DownloadProgress, VoiceCatalog};

/// The useful payload of a finished background task.
#[derive(Debug, Clone)]
pub enum TaskOutcome {
    Catalog(VoiceCatalog),
    Voice(VoiceInfo),
    Piper(PathBuf),
    Export(ExportSummary),
    Audiobook(AudiobookSummary),
    Waveform { book_id: Id, waveform: Waveform },
    Preview { voice_id: String },
    UpdateChecked(UpdateInfo),
    UpdateInstalled { version: String },
}

/// Snapshot of a background task for rendering.
#[derive(Debug, Clone, Default)]
pub struct TaskState {
    pub running: bool,
    pub fraction: f32,
    pub message: String,
    pub outcome: Option<Result<TaskOutcome, String>>,
}

/// Handle to a background catalog/download task.
pub struct TaskHandle {
    state: Arc<Mutex<TaskState>>,
}

impl TaskHandle {
    pub fn snapshot(&self) -> TaskState {
        self.state
            .lock()
            .map(|state| state.clone())
            .unwrap_or_default()
    }
}

pub fn start_catalog(workspace: Workspace, refresh: bool) -> TaskHandle {
    spawn("loading the voice catalog", move |_state| {
        let catalog = VoiceCatalog::load(&workspace.voices_dir(), refresh)
            .map_err(|error| error.to_string())?;
        Ok(TaskOutcome::Catalog(catalog))
    })
}

pub fn start_voice_download(workspace: Workspace, entry: CatalogEntry) -> TaskHandle {
    spawn("downloading voice", move |state| {
        let mut on_progress = |progress: DownloadProgress| {
            set_progress(&state, progress.received, progress.total, &progress.message);
        };
        let info = aurea_voices::download_voice(&workspace.voices_dir(), &entry, &mut on_progress)
            .map_err(|error| error.to_string())?;
        record_voice(&workspace, &info).map_err(|error| error.to_string())?;
        Ok(TaskOutcome::Voice(info))
    })
}

/// Downloads the voice if needed, synthesizes a short sample and plays it.
pub fn start_voice_preview(workspace: Workspace, entry: CatalogEntry) -> TaskHandle {
    spawn("preparing voice preview", move |state| {
        let phrase = preview_phrase(&entry.language);
        let directory = workspace.voices_dir().join(&entry.key);
        let info = if directory.is_dir() {
            inspect_voice(&directory).map_err(|error| error.to_string())?
        } else {
            let mut on_progress = |progress: DownloadProgress| {
                set_progress(&state, progress.received, progress.total, &progress.message);
            };
            let info =
                aurea_voices::download_voice(&workspace.voices_dir(), &entry, &mut on_progress)
                    .map_err(|error| error.to_string())?;
            record_voice(&workspace, &info).map_err(|error| error.to_string())?;
            info
        };
        let piper = aurea_voices::resolve_piper(&workspace.bin_dir()).map_err(|_| {
            "Piper is not installed; install it from the Voices tab to preview voices".to_owned()
        })?;
        let voice = PiperVoice::open(&info.path).map_err(|error| error.to_string())?;
        let synthesizer = PiperSynthesizer::new(voice, piper);
        let output = workspace
            .temp_dir()
            .join(format!("preview-{}.wav", info.id));
        synthesizer
            .synthesize(phrase, &output, 1.0)
            .map_err(|error| error.to_string())?;
        if let Ok(mut state) = state.lock() {
            state.message = "playing preview".to_owned();
            state.fraction = 1.0;
        }
        play_preview(&output).map_err(|error| error.to_string())?;
        Ok(TaskOutcome::Preview { voice_id: info.id })
    })
}

fn play_preview(path: &Path) -> Result<(), CoreError> {
    let (program, args): (PathBuf, Vec<&str>) = if let Ok(ffplay) = aurea_tts::find_binary("ffplay")
    {
        (ffplay, vec!["-nodisp", "-autoexit", "-loglevel", "quiet"])
    } else if cfg!(target_os = "macos") {
        (PathBuf::from("afplay"), Vec::new())
    } else {
        return Err(CoreError::MissingDependency(
            "ffplay is not available; install FFmpeg to preview voices".to_owned(),
        ));
    };
    let status = Command::new(&program)
        .args(&args)
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|error| {
            CoreError::MissingDependency(format!(
                "cannot play the preview with {}: {error}",
                program.display()
            ))
        })?;
    if !status.success() {
        return Err(CoreError::Audio(format!(
            "{} could not play the preview",
            program.display()
        )));
    }
    Ok(())
}

/// Checks the latest GitHub release without installing it.
pub fn start_update_check() -> TaskHandle {
    spawn("checking for updates", move |_state| {
        let info = update::check().map_err(|error| error.to_string())?;
        Ok(TaskOutcome::UpdateChecked(info))
    })
}

/// Downloads, verifies and installs the release described by `info`.
pub fn start_update_install(info: UpdateInfo) -> TaskHandle {
    spawn("downloading update", move |state| {
        let mut on_progress = |progress: UpdateProgress| {
            set_update_progress(&state, &progress);
        };
        update::install(&info, &mut on_progress).map_err(|error| error.to_string())?;
        Ok(TaskOutcome::UpdateInstalled {
            version: info.latest,
        })
    })
}

fn set_update_progress(state: &Arc<Mutex<TaskState>>, progress: &UpdateProgress) {
    if let Ok(mut state) = state.lock() {
        state.fraction = if progress.total == 0 {
            0.0
        } else {
            (progress.received as f32 / progress.total as f32).clamp(0.0, 1.0)
        };
        state.message = if progress.total != 0 && progress.message == "downloading update" {
            format!(
                "{}: {:.1} / {:.1} MB",
                progress.message,
                progress.received as f64 / 1_000_000.0,
                progress.total as f64 / 1_000_000.0
            )
        } else {
            progress.message.clone()
        };
    }
}

pub fn start_piper_install(workspace: Workspace, force: bool) -> TaskHandle {
    spawn("downloading the Piper runtime", move |state| {
        let mut on_progress = |progress: DownloadProgress| {
            set_progress(&state, progress.received, progress.total, &progress.message);
        };
        let binary = aurea_voices::install_piper(&workspace.bin_dir(), force, &mut on_progress)
            .map_err(|error| error.to_string())?;
        Ok(TaskOutcome::Piper(binary))
    })
}

/// Builds or refreshes the peak waveform of a converted bundle.
pub fn start_waveform(workspace: Workspace, book_id: Id, refresh: bool) -> TaskHandle {
    spawn("analyzing waveform", move |_state| {
        let store = workspace
            .open_store_read_only()
            .map_err(|error| error.to_string())?;
        let (_, bundle) = bundle_dir(&store, &workspace.output_dir(), &book_id)
            .map_err(|error| error.to_string())?;
        let ffmpeg = aurea_tts::find_binary("ffmpeg").map_err(|error| error.to_string())?;
        let waveform = load_or_build(&bundle, &ffmpeg, DEFAULT_BUCKETS, refresh)
            .map_err(|error| error.to_string())?;
        Ok(TaskOutcome::Waveform { book_id, waveform })
    })
}

/// Exports a converted bundle to a folder or a zip.
pub fn start_export(
    workspace: Workspace,
    book_id: Id,
    destination: PathBuf,
    zip: bool,
    force: bool,
    android: bool,
    format: Option<AudioFormat>,
) -> TaskHandle {
    spawn("exporting the bundle", move |_state| {
        let store = workspace
            .open_store_read_only()
            .map_err(|error| error.to_string())?;
        if let Some(format) = format {
            let summary = export_audiobook(
                &store,
                &workspace.output_dir(),
                &book_id,
                &destination,
                format,
                force,
            )
            .map_err(|error| error.to_string())?;
            return Ok(TaskOutcome::Audiobook(summary));
        }
        if android {
            export_android_sidecars(&store, &workspace.output_dir(), &book_id)
                .map_err(|error| error.to_string())?;
        }
        let summary = export_to_folder(
            &store,
            &workspace.output_dir(),
            &book_id,
            &destination,
            zip,
            force,
        )
        .map_err(|error| error.to_string())?;
        Ok(TaskOutcome::Export(summary))
    })
}

fn spawn<F>(initial: &str, work: F) -> TaskHandle
where
    F: FnOnce(Arc<Mutex<TaskState>>) -> Result<TaskOutcome, String> + Send + 'static,
{
    let state = Arc::new(Mutex::new(TaskState {
        running: true,
        message: initial.to_owned(),
        ..TaskState::default()
    }));
    let thread_state = Arc::clone(&state);
    std::thread::spawn(move || {
        let result = work(Arc::clone(&thread_state));
        if let Ok(mut state) = thread_state.lock() {
            state.running = false;
            if result.is_ok() {
                state.fraction = 1.0;
                state.message = "Done".to_owned();
            } else {
                state.message = match &result {
                    Ok(_) => "Done".to_owned(),
                    Err(error) => format!("Failed: {error}"),
                };
            }
            state.outcome = Some(result);
        }
    });
    TaskHandle { state }
}

fn set_progress(state: &Arc<Mutex<TaskState>>, received: u64, total: u64, message: &str) {
    if let Ok(mut state) = state.lock() {
        state.fraction = if total == 0 {
            0.0
        } else {
            received as f32 / total as f32
        };
        state.message = format!(
            "{}: {:.1} / {:.1} MB",
            message,
            received as f64 / 1_000_000.0,
            total as f64 / 1_000_000.0
        );
    }
}
