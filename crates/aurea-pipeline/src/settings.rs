//! User preferences persisted in the SQLite settings table.

use std::path::PathBuf;

use aurea_core::CoreError;
use aurea_store::Store;
use serde::{Deserialize, Serialize};

use crate::Workspace;

/// Key under which the JSON document lives in the settings table.
pub const SETTINGS_KEY: &str = "app.settings";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

impl Theme {
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }
}

/// Everything the desktop shell persists between sessions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Voice selected by default when a book is opened.
    pub default_voice: Option<String>,
    /// Default Piper speed (length scale is the inverse).
    pub default_speed: f32,
    /// Where converted bundles are written; None means the workspace output.
    pub output_dir: Option<PathBuf>,
    /// Default folder for exported bundles and zips.
    pub export_dir: Option<PathBuf>,
    /// Keep the per-chapter cache after a successful conversion.
    pub keep_temp: bool,
    /// Optional background audio mixed under speech during conversion.
    pub background_audio: Option<PathBuf>,
    /// Background gain relative to speech, 0.0..=1.0.
    pub background_volume: f32,
    pub theme: Theme,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            default_voice: None,
            default_speed: 1.0,
            output_dir: None,
            export_dir: None,
            keep_temp: false,
            background_audio: None,
            background_volume: crate::DEFAULT_BACKGROUND_VOLUME,
            theme: Theme::System,
        }
    }
}

impl Settings {
    /// Loads the stored settings, falling back to defaults for a missing or
    /// malformed document. A corrupt row never prevents the app from opening.
    pub fn load(store: &Store) -> Result<Self, CoreError> {
        let Some(raw) = store.get_setting(SETTINGS_KEY)? else {
            return Ok(Self::default());
        };
        Ok(serde_json::from_str(&raw).unwrap_or_default())
    }

    /// Validates, normalizes and stores the preferences.
    pub fn save(&mut self, store: &mut Store) -> Result<(), CoreError> {
        self.normalize();
        let raw = serde_json::to_string_pretty(self)
            .map_err(|error| CoreError::Storage(format!("cannot encode settings: {error}")))?;
        store.set_setting(SETTINGS_KEY, &raw)
    }

    pub fn normalize(&mut self) {
        self.default_speed = self.default_speed.clamp(0.5, 2.0);
        if !self.background_volume.is_finite() {
            self.background_volume = crate::DEFAULT_BACKGROUND_VOLUME;
        }
        self.background_volume = self.background_volume.clamp(0.0, 1.0);
        if self
            .background_audio
            .as_ref()
            .is_some_and(|path| path.as_os_str().is_empty())
        {
            self.background_audio = None;
        }
        if self
            .output_dir
            .as_ref()
            .is_some_and(|path| path.as_os_str().is_empty())
        {
            self.output_dir = None;
        }
        if self
            .export_dir
            .as_ref()
            .is_some_and(|path| path.as_os_str().is_empty())
        {
            self.export_dir = None;
        }
    }

    pub fn effective_output_dir(&self, workspace: &Workspace) -> PathBuf {
        self.output_dir
            .clone()
            .unwrap_or_else(|| workspace.output_dir())
    }

    pub fn effective_export_dir(&self, workspace: &Workspace) -> PathBuf {
        self.export_dir
            .clone()
            .unwrap_or_else(|| workspace.root().join("export"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_round_trip() {
        let store = Store::open_in_memory().unwrap();
        let settings = Settings::load(&store).unwrap();
        assert_eq!(settings, Settings::default());
        assert_eq!(settings.theme, Theme::System);
        assert_eq!(settings.default_speed, 1.0);
    }

    #[test]
    fn saves_and_loads_preferences() {
        let mut store = Store::open_in_memory().unwrap();
        let mut settings = Settings {
            default_voice: Some("es_ES-carlfm-x_low".to_owned()),
            default_speed: 1.2,
            output_dir: Some(PathBuf::from("/tmp/audio")),
            export_dir: Some(PathBuf::from("/media/usb")),
            keep_temp: true,
            background_audio: Some(PathBuf::from("/tmp/rain.ogg")),
            background_volume: 0.2,
            theme: Theme::Dark,
        };
        settings.save(&mut store).unwrap();
        let loaded = Settings::load(&store).unwrap();
        assert_eq!(loaded, settings);
    }

    #[test]
    fn normalizes_out_of_range_values() {
        let mut store = Store::open_in_memory().unwrap();
        let mut settings = Settings {
            default_speed: 9.0,
            output_dir: Some(PathBuf::new()),
            export_dir: Some(PathBuf::new()),
            ..Settings::default()
        };
        settings.save(&mut store).unwrap();
        assert_eq!(settings.default_speed, 2.0);
        assert_eq!(settings.output_dir, None);
        assert_eq!(settings.export_dir, None);
    }

    #[test]
    fn drops_legacy_font_scale_from_stored_settings() {
        let mut store = Store::open_in_memory().unwrap();
        store
            .set_setting(
                SETTINGS_KEY,
                r#"{"font_scale":1.3,"default_speed":1.1,"theme":"dark"}"#,
            )
            .unwrap();
        let mut loaded = Settings::load(&store).unwrap();
        assert_eq!(loaded.default_speed, 1.1);
        assert_eq!(loaded.theme, Theme::Dark);
        loaded.save(&mut store).unwrap();
        let saved = store.get_setting(SETTINGS_KEY).unwrap().unwrap();
        assert!(!saved.contains("font_scale"));
    }

    #[test]
    fn malformed_document_falls_back_to_defaults() {
        let mut store = Store::open_in_memory().unwrap();
        store.set_setting(SETTINGS_KEY, "{not json").unwrap();
        assert_eq!(Settings::load(&store).unwrap(), Settings::default());
    }
}
