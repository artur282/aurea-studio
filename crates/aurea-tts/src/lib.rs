//! Piper synthesis and FFmpeg encoding for Aurea Studio.
//!
//! The pipeline synthesizes one WAV per sentence, measures real frame counts,
//! concatenates them into Ogg/Opus and writes sentence marks from those
//! measurements. Piper speed uses `--length_scale = 1 / speed`.

mod convert;
mod encode;
mod synthesize;
mod voice;
mod wav;

pub use convert::{
    assemble_marks, convert_chapter, write_marks, ChapterAudio, ConvertOptions, SentenceAudio,
};
pub use encode::{Encoder, FfmpegEncoder, DEFAULT_OPUS_BITRATE};
pub use synthesize::{PiperSynthesizer, Synthesizer};
pub use voice::{
    inspect_voice, install_voice, list_voices, parse_voice_name, PiperVoice, VoiceInfo,
};
pub use wav::wav_duration_ms;

use std::path::PathBuf;

use aurea_core::CoreError;

/// Best-effort version string of a tool, first line of `--version`.
pub fn binary_version(path: &std::path::Path) -> Option<String> {
    let output = std::process::Command::new(path)
        .arg("--version")
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let first = text.lines().next().unwrap_or("").trim();
    (!first.is_empty()).then(|| first.to_owned())
}

/// Looks up an executable in `PATH`.
pub fn find_binary(name: &str) -> Result<PathBuf, CoreError> {
    let candidate = PathBuf::from(name);
    if candidate.components().count() > 1 || candidate.is_absolute() {
        return candidate.is_file().then_some(candidate).ok_or_else(|| {
            CoreError::MissingDependency(format!("{name} is not installed or not in PATH"))
        });
    }
    if let Some(paths) = std::env::var_os("PATH") {
        for directory in std::env::split_paths(&paths) {
            let path = directory.join(name);
            if path.is_file() {
                return Ok(path);
            }
        }
    }
    Err(CoreError::MissingDependency(format!(
        "{name} is not installed or not in PATH"
    )))
}
