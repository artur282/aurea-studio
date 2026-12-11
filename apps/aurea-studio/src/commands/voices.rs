use std::path::Path;

use aurea_core::CoreError;
use aurea_pipeline::{install_voice, list_voices, Workspace};
use serde_json::json;

/// Lists installed Piper voices from the voices folder.
pub fn list(workspace: &Workspace, as_json: bool) -> Result<(), CoreError> {
    let voices = list_voices(workspace)?;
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
    let info = install_voice(workspace, source)?;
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
