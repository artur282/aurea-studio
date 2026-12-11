use std::path::Path;

use aurea_core::{now_rfc3339, CoreError, Voice};
use serde_json::json;

use crate::workspace::Workspace;

/// Lists installed Piper voices from the voices folder.
pub fn list(workspace: &Workspace, as_json: bool) -> Result<(), CoreError> {
    let voices = aurea_tts::list_voices(&workspace.voices_dir())?;
    if as_json {
        let rows: Vec<_> = voices
            .iter()
            .map(|voice| {
                json!({
                    "id": voice.id,
                    "name": voice.name,
                    "language": voice.language,
                    "quality": voice.quality,
                    "sample_rate": voice.sample_rate,
                    "path": voice.path,
                })
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&rows).unwrap_or_default()
        );
        return Ok(());
    }
    if voices.is_empty() {
        println!(
            "No voices installed. Run `aurea-studio voices install <voice-dir>` with a Piper voice \
             folder containing voice.onnx and its JSON config."
        );
        return Ok(());
    }
    println!("{:<28} {:<8} {:<8} RATE", "ID", "LANGUAGE", "QUALITY");
    for voice in voices {
        println!(
            "{:<28} {:<8} {:<8} {}",
            voice.id, voice.language, voice.quality, voice.sample_rate
        );
    }
    Ok(())
}

/// Installs a local voice folder into the voices directory.
pub fn install(workspace: &Workspace, source: &Path, as_json: bool) -> Result<(), CoreError> {
    std::fs::create_dir_all(workspace.voices_dir())?;
    let info = aurea_tts::install_voice(source, &workspace.voices_dir())?;
    let mut store = workspace.open_store()?;
    store.upsert_voice(&Voice {
        id: info.id.clone(),
        name: info.name.clone(),
        language: info.language.clone(),
        quality: info.quality.clone(),
        path: info.path.clone(),
        sample_rate: info.sample_rate,
        installed_at: now_rfc3339(),
    })?;
    if as_json {
        println!(
            "{}",
            json!({
                "status": "installed",
                "id": info.id,
                "language": info.language,
                "quality": info.quality,
                "sample_rate": info.sample_rate,
                "path": info.path,
            })
        );
    } else {
        println!(
            "Installed {} ({} · {} · {} Hz)",
            info.id, info.language, info.quality, info.sample_rate
        );
    }
    Ok(())
}
