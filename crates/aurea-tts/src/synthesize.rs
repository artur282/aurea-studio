use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use aurea_core::CoreError;

use crate::find_binary;
use crate::voice::PiperVoice;

/// Renders text to a WAV file.
pub trait Synthesizer {
    /// Synthesizes `text` into `output_wav`. `speed` is a multiplier: 2.0 is
    /// twice as fast.
    fn synthesize(&self, text: &str, output_wav: &Path, speed: f32) -> Result<(), CoreError>;

    /// Synthesizes `text` with an optional voice override. Implementors that
    /// only know one voice keep using it and ignore the override.
    fn synthesize_for(
        &self,
        voice: Option<&str>,
        text: &str,
        output_wav: &Path,
        speed: f32,
    ) -> Result<(), CoreError> {
        let _ = voice;
        self.synthesize(text, output_wav, speed)
    }
}

/// Piper-backed synthesizer that runs the `piper` binary as a subprocess.
///
/// Speed is implemented with `--length_scale = 1 / speed`; the text is sent on
/// stdin and never written to logs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PiperSynthesizer {
    pub voice: PiperVoice,
    pub binary: PathBuf,
}

impl PiperSynthesizer {
    pub fn new(voice: PiperVoice, binary: PathBuf) -> Self {
        Self { voice, binary }
    }

    pub fn discover(voice_dir: &Path) -> Result<Self, CoreError> {
        Ok(Self::new(
            PiperVoice::open(voice_dir)?,
            find_binary("piper")?,
        ))
    }
}

impl Synthesizer for PiperSynthesizer {
    fn synthesize(&self, text: &str, output_wav: &Path, speed: f32) -> Result<(), CoreError> {
        if !speed.is_finite() || speed <= 0.0 {
            return Err(CoreError::InvalidInput(
                "speed must be a positive number".to_owned(),
            ));
        }
        if text.trim().is_empty() {
            return Err(CoreError::InvalidInput(
                "cannot synthesize empty text".to_owned(),
            ));
        }
        if let Some(parent) = output_wav.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut child = Command::new(&self.binary)
            .arg("--model")
            .arg(&self.voice.model)
            .arg("--config")
            .arg(&self.voice.config)
            .arg("--output_file")
            .arg(output_wav)
            .arg("--length_scale")
            .arg(format!("{:.6}", 1.0 / speed))
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| CoreError::MissingDependency(format!("cannot run piper: {error}")))?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(text.as_bytes()).map_err(|error| {
                CoreError::Audio(format!("cannot write text to piper: {error}"))
            })?;
        }
        let output = child
            .wait_with_output()
            .map_err(|error| CoreError::Audio(format!("piper did not finish: {error}")))?;
        if output.status.success() {
            return Ok(());
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        let lines: Vec<&str> = stderr.lines().rev().take(5).collect();
        let tail = lines.into_iter().rev().collect::<Vec<_>>().join("\n");
        Err(CoreError::Audio(format!("piper failed: {tail}")))
    }
}
