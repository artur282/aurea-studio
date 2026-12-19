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

/// Removes an installed voice package from the voices root.
///
/// Only a direct child directory whose name is a single path component is
/// removed. Returns `false` when the voice is not present.
pub fn remove_voice(voices_root: &Path, id: &str) -> Result<bool, CoreError> {
    let mut components = Path::new(id).components();
    let valid = !id.contains(['/', '\\'])
        && matches!(components.next(), Some(std::path::Component::Normal(_)))
        && components.next().is_none();
    if !valid {
        return Err(CoreError::InvalidInput(format!("invalid voice id '{id}'")));
    }
    let directory = voices_root.join(id);
    if !directory.exists() {
        return Ok(false);
    }
    if !directory.is_dir() {
        return Err(CoreError::InvalidInput(format!(
            "{} is not a voice directory",
            directory.display()
        )));
    }
    std::fs::remove_dir_all(&directory).map_err(|error| {
        CoreError::Io(format!("cannot remove {}: {error}", directory.display()))
    })?;
    Ok(true)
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
        let config = bundled_piper_config(&config)?;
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

/// Returns a config path the bundled Piper 1.2.0 can load.
///
/// Newer voices use `vowel_clusters` and list diphthongs such as `aɪ` as
/// multi-codepoint keys. Piper 1.2.0 rejects any phoneme key that is not one
/// codepoint, so we keep a sanitized copy beside the original config and pass
/// that copy to Piper.
fn bundled_piper_config(config: &Path) -> Result<PathBuf, CoreError> {
    let bytes = std::fs::read(config)
        .map_err(|error| CoreError::Io(format!("cannot read {}: {error}", config.display())))?;
    let mut value: serde_json::Value = serde_json::from_slice(&bytes).map_err(|error| {
        CoreError::InvalidInput(format!(
            "invalid voice config {}: {error}",
            config.display()
        ))
    })?;
    if !sanitize_config_for_bundled_piper(&mut value) {
        return Ok(config.to_path_buf());
    }
    let sanitized = serde_json::to_vec(&value).map_err(|error| {
        CoreError::InvalidInput(format!(
            "cannot serialize voice config {}: {error}",
            config.display()
        ))
    })?;
    let sidecar = config.with_extension("compat.json");
    if std::fs::read(&sidecar).ok().as_deref() == Some(sanitized.as_slice()) {
        return Ok(sidecar);
    }
    write_config_atomically(&sidecar, &sanitized)?;
    Ok(sidecar)
}

fn sanitize_config_for_bundled_piper(value: &mut serde_json::Value) -> bool {
    let mut changed = false;
    if let Some(serde_json::Value::Object(map)) = value.get_mut("phoneme_id_map") {
        let before = map.len();
        map.retain(|key, _| key.chars().count() == 1);
        changed |= map.len() != before;
    }
    if let Some(serde_json::Value::Object(map)) = value.get_mut("phoneme_map") {
        let before = map.len();
        map.retain(|key, targets| {
            key.chars().count() == 1
                && targets.as_array().is_some_and(|targets| {
                    targets.iter().all(|target| {
                        target
                            .as_str()
                            .is_some_and(|text| text.chars().count() == 1)
                    })
                })
        });
        changed |= map.len() != before;
    }
    if let Some(silence) = value
        .get_mut("inference")
        .and_then(|inference| inference.get_mut("phoneme_silence"))
        .and_then(|silence| silence.as_object_mut())
    {
        let before = silence.len();
        silence.retain(|key, _| key.chars().count() == 1);
        changed |= silence.len() != before;
    }
    changed
}

fn write_config_atomically(path: &Path, contents: &[u8]) -> Result<(), CoreError> {
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("config.json");
    let temporary = parent.join(format!(
        ".{name}.{}.{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&temporary, contents)
        .map_err(|error| CoreError::Io(format!("cannot write {}: {error}", temporary.display())))?;
    #[cfg(windows)]
    let _ = std::fs::remove_file(path);
    if let Err(error) = std::fs::rename(&temporary, path) {
        let _ = std::fs::remove_file(&temporary);
        if std::fs::read(path).ok().as_deref() == Some(contents) {
            return Ok(());
        }
        return Err(CoreError::Io(format!(
            "cannot write {}: {error}",
            path.display()
        )));
    }
    Ok(())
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
