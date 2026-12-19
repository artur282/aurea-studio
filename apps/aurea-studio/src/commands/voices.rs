use std::path::Path;

use aurea_core::CoreError;
use aurea_pipeline::{install_voice, list_voices, record_voice, Workspace};
use aurea_voices::{DownloadProgress, VoiceCatalog};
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
            "No voices installed. Run `aurea-studio voices catalog` and then \
             `aurea-studio voices download <id>`."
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

/// Lists downloadable voices from the public catalog.
pub fn catalog(
    workspace: &Workspace,
    refresh: bool,
    language: Option<&str>,
    search: Option<&str>,
    as_json: bool,
) -> Result<(), CoreError> {
    let catalog = VoiceCatalog::load(&workspace.voices_dir(), refresh)?;
    let mut entries = match search {
        Some(query) => catalog.search(query),
        None => catalog.voices(),
    };
    if let Some(language) = language {
        let wanted = language.to_ascii_lowercase();
        entries.retain(|entry| {
            entry.language.code.to_ascii_lowercase() == wanted
                || entry.language.family.to_ascii_lowercase() == wanted
        });
    }
    if as_json {
        let rows: Vec<_> = entries
            .iter()
            .map(|entry| {
                json!({
                    "id": entry.key,
                    "name": entry.name,
                    "language": entry.language.code,
                    "language_name": entry.language.name_english,
                    "quality": entry.quality,
                    "num_speakers": entry.num_speakers,
                    "size_bytes": entry.total_size(),
                })
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&rows).unwrap_or_default()
        );
        return Ok(());
    }
    if entries.is_empty() {
        println!("No voices match the filter.");
        return Ok(());
    }
    println!("{:<28} {:<8} {:<8} {:>8}", "ID", "LANG", "QUALITY", "SIZE");
    for entry in &entries {
        println!(
            "{:<28} {:<8} {:<8} {:>6.1} MB",
            entry.key,
            entry.language.code,
            entry.quality,
            entry.total_size() as f64 / 1_000_000.0
        );
    }
    println!(
        "\n{} voices. Download one with `aurea-studio voices download <id>`.",
        entries.len()
    );
    Ok(())
}

/// Downloads a catalog voice into the workspace and records it in the store.
pub fn download(
    workspace: &Workspace,
    id: &str,
    refresh: bool,
    as_json: bool,
) -> Result<(), CoreError> {
    let catalog = VoiceCatalog::load(&workspace.voices_dir(), refresh)?;
    let entry = catalog.get(id).ok_or_else(|| {
        CoreError::NotFound(format!(
            "voice {id} is not in the catalog; run `aurea-studio voices catalog --search {id}`"
        ))
    })?;
    let mut last_percent = u64::MAX;
    let mut progress = |progress: DownloadProgress| {
        if as_json {
            return;
        }
        let percent = percent(progress.received, progress.total);
        if percent != last_percent {
            last_percent = percent;
            eprint!(
                "\r{}: {:>3}% ({:.1} / {:.1} MB)",
                progress.message,
                percent,
                progress.received as f64 / 1_000_000.0,
                progress.total as f64 / 1_000_000.0
            );
        }
    };
    let info = aurea_voices::download_voice(&workspace.voices_dir(), entry, &mut progress)?;
    if !as_json {
        eprintln!();
    }
    record_voice(workspace, &info)?;
    if as_json {
        println!(
            "{}",
            json!({
                "status": "downloaded",
                "id": info.id,
                "language": info.language,
                "quality": info.quality,
                "sample_rate": info.sample_rate,
                "path": info.path,
            })
        );
    } else {
        println!(
            "Downloaded {} ({} · {} · {} Hz)",
            info.id, info.language, info.quality, info.sample_rate
        );
    }
    Ok(())
}

/// Removes an installed voice from the workspace.
pub fn remove(workspace: &Workspace, id: &str, as_json: bool) -> Result<(), CoreError> {
    aurea_pipeline::remove_voice(workspace, id)?;
    if as_json {
        println!("{}", json!({"status": "removed", "id": id}));
    } else {
        println!("Removed {id}");
    }
    Ok(())
}

/// Downloads the managed Piper runtime into the workspace.
pub fn piper_install(workspace: &Workspace, force: bool, as_json: bool) -> Result<(), CoreError> {
    let mut last_percent = u64::MAX;
    let mut progress = |progress: DownloadProgress| {
        if as_json {
            return;
        }
        let percent = percent(progress.received, progress.total);
        if percent != last_percent {
            last_percent = percent;
            eprint!(
                "\r{}: {:>3}% ({:.1} MB)",
                progress.message,
                percent,
                progress.received as f64 / 1_000_000.0
            );
        }
    };
    let binary = aurea_voices::install_piper(&workspace.bin_dir(), force, &mut progress)?;
    if !as_json {
        eprintln!();
    }
    let version = aurea_tts::binary_version(&binary);
    if as_json {
        println!(
            "{}",
            json!({"status": "installed", "path": binary, "version": version})
        );
    } else {
        println!(
            "Piper installed at {}{}",
            binary.display(),
            version
                .map(|version| format!(" ({version})"))
                .unwrap_or_default()
        );
    }
    Ok(())
}

fn percent(received: u64, total: u64) -> u64 {
    received.saturating_mul(100).checked_div(total).unwrap_or(0)
}

/// Reports whether a Piper runtime is available.
pub fn piper_status(workspace: &Workspace, as_json: bool) -> Result<(), CoreError> {
    let resolved = aurea_voices::resolve_piper(&workspace.bin_dir());
    match resolved {
        Ok(binary) => {
            let version = aurea_tts::binary_version(&binary);
            if as_json {
                println!(
                    "{}",
                    json!({"installed": true, "path": binary, "version": version})
                );
            } else {
                println!(
                    "Piper: {}{}",
                    binary.display(),
                    version
                        .map(|version| format!(" ({version})"))
                        .unwrap_or_default()
                );
            }
        }
        Err(error) => {
            if as_json {
                println!(
                    "{}",
                    json!({"installed": false, "error": error.to_string()})
                );
            } else {
                println!("Piper is not installed. Run `aurea-studio piper install`.");
            }
        }
    }
    Ok(())
}
