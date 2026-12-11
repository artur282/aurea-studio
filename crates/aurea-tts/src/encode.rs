use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use aurea_core::CoreError;

use crate::find_binary;

/// Default Opus bitrate for audiobooks (mono).
pub const DEFAULT_OPUS_BITRATE: &str = "48k";

/// Encodes WAV audio into Ogg/Opus.
pub trait Encoder {
    fn encode_file(&self, input: &Path, output: &Path) -> Result<(), CoreError>;
    fn encode_concat(&self, inputs: &[PathBuf], output: &Path) -> Result<(), CoreError>;
}

/// FFmpeg-backed encoder. FFmpeg is a runtime dependency detected at startup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FfmpegEncoder {
    pub binary: PathBuf,
    pub bitrate: String,
}

impl FfmpegEncoder {
    pub fn new(binary: PathBuf) -> Self {
        Self {
            binary,
            bitrate: DEFAULT_OPUS_BITRATE.to_owned(),
        }
    }

    pub fn discover() -> Result<Self, CoreError> {
        Ok(Self::new(find_binary("ffmpeg")?))
    }

    fn run(&self, args: Vec<OsString>) -> Result<(), CoreError> {
        let output = Command::new(&self.binary)
            .args(&args)
            .output()
            .map_err(|error| CoreError::MissingDependency(format!("cannot run ffmpeg: {error}")))?;
        if output.status.success() {
            return Ok(());
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        let lines: Vec<&str> = stderr.lines().rev().take(5).collect();
        let tail = lines.into_iter().rev().collect::<Vec<_>>().join("\n");
        Err(CoreError::Audio(format!("ffmpeg failed: {tail}")))
    }
}

impl Encoder for FfmpegEncoder {
    fn encode_file(&self, input: &Path, output: &Path) -> Result<(), CoreError> {
        if let Some(parent) = output.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let args: Vec<OsString> = vec![
            "-y".into(),
            "-loglevel".into(),
            "error".into(),
            "-i".into(),
            input.into(),
            "-c:a".into(),
            "libopus".into(),
            "-b:a".into(),
            self.bitrate.clone().into(),
            "-ac".into(),
            "1".into(),
            "-f".into(),
            "opus".into(),
            output.into(),
        ];
        self.run(args)
    }

    fn encode_concat(&self, inputs: &[PathBuf], output: &Path) -> Result<(), CoreError> {
        if inputs.is_empty() {
            return Err(CoreError::InvalidInput("no WAV files to encode".to_owned()));
        }
        if let Some(parent) = output.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let list = concat_list_path(output);
        let mut content = String::new();
        for input in inputs {
            content.push_str(&format!("file '{}'\n", escape_concat_path(input)));
        }
        std::fs::write(&list, content)
            .map_err(|error| CoreError::Io(format!("cannot write {}: {error}", list.display())))?;
        let args: Vec<OsString> = vec![
            "-y".into(),
            "-loglevel".into(),
            "error".into(),
            "-f".into(),
            "concat".into(),
            "-safe".into(),
            "0".into(),
            "-i".into(),
            list.clone().into(),
            "-c:a".into(),
            "libopus".into(),
            "-b:a".into(),
            self.bitrate.clone().into(),
            "-ac".into(),
            "1".into(),
            "-f".into(),
            "opus".into(),
            output.into(),
        ];
        let result = self.run(args);
        let _ = std::fs::remove_file(&list);
        result
    }
}

fn concat_list_path(output: &Path) -> PathBuf {
    let mut name = output
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("audio")
        .to_owned();
    name.push_str(".concat.txt");
    output.with_file_name(name)
}

fn escape_concat_path(path: &Path) -> String {
    path.display().to_string().replace('\'', "'\\''")
}
