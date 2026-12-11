pub mod convert;
pub mod import;
pub mod jobs;
pub mod library;
pub mod voices;

use std::path::Path;

use aurea_core::CoreError;

/// Writes pretty JSON atomically: `<path>.tmp` then rename.
pub fn write_json_atomic(path: &Path, value: &serde_json::Value) -> Result<(), CoreError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = format!(
        "{}\n",
        serde_json::to_string_pretty(value)
            .map_err(|error| CoreError::InvalidInput(format!("cannot serialize JSON: {error}")))?
    );
    let temporary = std::path::PathBuf::from(format!("{}.tmp", path.display()));
    std::fs::write(&temporary, json)?;
    std::fs::rename(&temporary, path)
        .map_err(|error| CoreError::Io(format!("cannot publish {}: {error}", path.display())))
}
