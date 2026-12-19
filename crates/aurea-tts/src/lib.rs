//! Piper synthesis and FFmpeg encoding for Aurea Studio.
//!
//! The pipeline synthesizes one WAV per sentence, measures real frame counts,
//! concatenates them into Ogg/Opus and writes sentence marks from those
//! measurements. Piper speed uses `--length_scale = 1 / speed`.

mod convert;
mod encode;
mod mix;
mod synthesize;
mod voice;
mod wav;

pub use convert::{
    assemble_marks, convert_chapter, convert_chapter_with, write_marks, ChapterAudio,
    ConvertOptions, SentenceAudio, SentenceInput,
};
pub use encode::{Encoder, FfmpegEncoder, DEFAULT_OPUS_BITRATE};
pub use mix::mix_background;
pub use synthesize::{PiperSynthesizer, Synthesizer};
pub use voice::{
    inspect_voice, install_voice, list_voices, parse_voice_name, remove_voice, PiperVoice,
    VoiceInfo,
};
pub use wav::wav_duration_ms;

use std::path::PathBuf;

use aurea_core::CoreError;

/// Best-effort version string of a tool.
///
/// Tries `--version` and then `-version` (FFmpeg uses the latter) and reads
/// stdout, falling back to stderr.
pub fn binary_version(path: &std::path::Path) -> Option<String> {
    for flag in ["--version", "-version"] {
        let Ok(output) = std::process::Command::new(path).arg(flag).output() else {
            continue;
        };
        if !output.status.success() {
            continue;
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let text = if stdout.trim().is_empty() {
            stderr
        } else {
            stdout
        };
        if let Some(first) = text
            .lines()
            .next()
            .map(str::trim)
            .filter(|line| !line.is_empty())
        {
            return Some(first.to_owned());
        }
    }
    None
}

/// Finds the read-only voices directory shipped inside an installer.
///
/// Linux .deb/AppImage: `<prefix>/share/aurea-studio/voices`.
/// macOS: `Contents/Resources/voices` inside the .app.
/// Windows and portable tarballs: `voices` beside the executable.
/// A development checkout has no bundled directory and returns `None`.
pub fn bundled_voices_dir() -> Option<PathBuf> {
    let executable = std::env::current_exe().ok()?;
    let base = executable.parent()?;
    [
        base.join("../share/aurea-studio/voices"),
        base.join("voices"),
        base.join("../Resources/voices"),
    ]
    .into_iter()
    .find(|candidate| candidate.is_dir())
}

/// Looks up an executable in `PATH`.
pub fn find_binary(name: &str) -> Result<PathBuf, CoreError> {
    let candidate = PathBuf::from(name);
    if candidate.components().count() > 1 || candidate.is_absolute() {
        return candidate.is_file().then_some(candidate).ok_or_else(|| {
            CoreError::MissingDependency(format!("{name} is not installed or not in PATH"))
        });
    }
    let override_name = match name {
        "ffmpeg" => Some("AUREA_FFMPEG"),
        "piper" => Some("AUREA_PIPER"),
        _ => None,
    };
    if let Some(variable) = override_name {
        if let Some(value) = std::env::var_os(variable).filter(|value| !value.is_empty()) {
            let path = PathBuf::from(value);
            if path.is_file() {
                return Ok(path);
            }
            return Err(CoreError::MissingDependency(format!(
                "{variable} points to {}, which is not a file",
                path.display()
            )));
        }
    }
    #[cfg(windows)]
    let candidates = [name.to_owned(), format!("{name}.exe")];
    #[cfg(not(windows))]
    let candidates = [name.to_owned()];
    if let Some(paths) = std::env::var_os("PATH") {
        for directory in std::env::split_paths(&paths) {
            for candidate in &candidates {
                let path = directory.join(candidate);
                if path.is_file() {
                    return Ok(path);
                }
            }
        }
    }
    Err(CoreError::MissingDependency(format!(
        "{name} is not installed or not in PATH"
    )))
}
