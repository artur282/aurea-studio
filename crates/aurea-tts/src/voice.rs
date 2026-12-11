use std::path::{Path, PathBuf};

use aurea_core::CoreError;

/// Metadata of a Piper voice package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceInfo {
    pub id: String,
    pub name: String,
    pub language: String,
    pub quality: String,
    pub path: PathBuf,
    pub sample_rate: u32,
}

/// Splits `es_ES-sharvard-medium` into (language, name, quality).
///
/// Names with fewer than three segments degrade gracefully: the quality is
/// `unknown` and the whole string becomes the name.
pub fn parse_voice_name(directory_name: &str) -> (String, String, String) {
    let parts: Vec<&str> = directory_name.split('-').collect();
    if parts.len() >= 3 {
        (
            parts[0].to_owned(),
            parts[1].to_owned(),
            parts[2..].join("-"),
        )
    } else if parts.len() == 2 {
        (
            parts[0].to_owned(),
            parts[1].to_owned(),
            "unknown".to_owned(),
        )
    } else {
        (
            "und".to_owned(),
            directory_name.to_owned(),
            "unknown".to_owned(),
        )
    }
}

/// Reads a voice package from a directory containing one `.onnx` model and its
/// JSON config.
pub fn inspect_voice(dir: &Path) -> Result<VoiceInfo, CoreError> {
    let model = find_model(dir)?;
    let config = config_for(dir, &model)?;
    let sample_rate = read_sample_rate(&config)?;
    let directory_name = dir
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| CoreError::InvalidInput(format!("{} has no directory name", dir.display())))?
        .to_owned();
    let (language, name, quality) = parse_voice_name(&directory_name);
    Ok(VoiceInfo {
        id: directory_name,
        name,
        language,
        quality,
        path: dir.to_path_buf(),
        sample_rate,
    })
}

/// Lists every valid voice package under a root. A missing root is empty.
pub fn list_voices(root: &Path) -> Result<Vec<VoiceInfo>, CoreError> {
    let mut voices = Vec::new();
    let entries = match std::fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(voices),
        Err(error) => {
            return Err(CoreError::Io(format!(
                "cannot read {}: {error}",
                root.display()
            )))
        }
    };
    for entry in entries {
        let entry = entry.map_err(|error| CoreError::Io(error.to_string()))?;
        if !entry.path().is_dir() {
            continue;
        }
        if let Ok(voice) = inspect_voice(&entry.path()) {
            voices.push(voice);
        }
    }
    voices.sort_by(|left, right| (&left.language, &left.name).cmp(&(&right.language, &right.name)));
    Ok(voices)
}

/// Copies a local voice package into the voices root. It never uses the network.
pub fn install_voice(source_dir: &Path, voices_root: &Path) -> Result<VoiceInfo, CoreError> {
    let source = inspect_voice(source_dir)?;
    let destination = voices_root.join(&source.id);
    if destination.exists() {
        return Err(CoreError::Duplicate(format!(
            "voice {} is already installed",
            source.id
        )));
    }
    std::fs::create_dir_all(&destination)?;
    let entries = std::fs::read_dir(source_dir)
        .map_err(|error| CoreError::Io(format!("cannot read {}: {error}", source_dir.display())))?;
    for entry in entries {
        let entry = entry.map_err(|error| CoreError::Io(error.to_string()))?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let extension = path
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or_default();
        if extension == "onnx" || extension == "json" {
            let target = destination.join(entry.file_name());
            std::fs::copy(&path, &target).map_err(|error| {
                CoreError::Io(format!("cannot copy {}: {error}", path.display()))
            })?;
        }
    }
    inspect_voice(&destination)
}

/// A Piper voice package: an ONNX model plus its JSON config.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PiperVoice {
    pub name: String,
    pub model: PathBuf,
    pub config: PathBuf,
}

impl PiperVoice {
    pub fn open(dir: &Path) -> Result<Self, CoreError> {
        let model = find_model(dir)?;
        let config = config_for(dir, &model)?;
        let name = dir
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("voice")
            .to_owned();
        Ok(Self {
            name,
            model,
            config,
        })
    }

    pub fn sample_rate(&self) -> Result<u32, CoreError> {
        read_sample_rate(&self.config)
    }
}

fn find_model(dir: &Path) -> Result<PathBuf, CoreError> {
    let entries = std::fs::read_dir(dir).map_err(|error| {
        CoreError::InvalidInput(format!(
            "cannot read voice directory {}: {error}",
            dir.display()
        ))
    })?;
    let mut models = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| CoreError::Io(error.to_string()))?;
        let path = entry.path();
        if path.extension().and_then(|extension| extension.to_str()) == Some("onnx") {
            models.push(path);
        }
    }
    match models.len() {
        1 => Ok(models.remove(0)),
        0 => Err(CoreError::InvalidInput(format!(
            "{} contains no .onnx model",
            dir.display()
        ))),
        _ => Err(CoreError::InvalidInput(format!(
            "{} contains more than one .onnx model",
            dir.display()
        ))),
    }
}

fn config_for(dir: &Path, model: &Path) -> Result<PathBuf, CoreError> {
    let alongside = PathBuf::from(format!("{}.json", model.display()));
    if alongside.is_file() {
        return Ok(alongside);
    }
    let config = dir.join("config.json");
    if config.is_file() {
        return Ok(config);
    }
    Err(CoreError::InvalidInput(format!(
        "{} has no voice config JSON",
        dir.display()
    )))
}

fn read_sample_rate(config: &Path) -> Result<u32, CoreError> {
    let bytes = std::fs::read(config)
        .map_err(|error| CoreError::Io(format!("cannot read {}: {error}", config.display())))?;
    let value: serde_json::Value = serde_json::from_slice(&bytes).map_err(|error| {
        CoreError::InvalidInput(format!(
            "invalid voice config {}: {error}",
            config.display()
        ))
    })?;
    let rate = value
        .get("audio")
        .and_then(|audio| audio.get("sample_rate"))
        .or_else(|| value.get("sample_rate"))
        .and_then(|rate| rate.as_u64())
        .unwrap_or(22_050);
    Ok(rate as u32)
}
