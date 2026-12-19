//! User preferences persisted in the SQLite settings table.

use std::path::PathBuf;

use aurea_core::CoreError;
use aurea_store::Store;
use serde::{Deserialize, Serialize};

use crate::Workspace;

/// Key under which the JSON document lives in the settings table.
pub const SETTINGS_KEY: &str = "app.settings";

/// Interface personality: typography, shape, spacing and panel treatment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Hash)]
#[serde(rename_all = "kebab-case")]
pub enum UiStyle {
    #[default]
    PressingRoom,
    ReadingRoom,
    TapeDeck,
    Blueprint,
}

impl UiStyle {
    pub const ALL: [Self; 4] = [
        Self::PressingRoom,
        Self::ReadingRoom,
        Self::TapeDeck,
        Self::Blueprint,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::PressingRoom => "Pressing Room",
            Self::ReadingRoom => "Reading Room",
            Self::TapeDeck => "Tape Deck",
            Self::Blueprint => "Blueprint",
        }
    }
}

/// Curated color palette; every preset has light and dark variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Hash)]
#[serde(rename_all = "kebab-case")]
pub enum ColorPalette {
    #[default]
    PressInk,
    Botanical,
    Harbor,
    Lamplight,
    MonoInk,
}

impl ColorPalette {
    pub const ALL: [Self; 5] = [
        Self::PressInk,
        Self::Botanical,
        Self::Harbor,
        Self::Lamplight,
        Self::MonoInk,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::PressInk => "Press ink",
            Self::Botanical => "Botanical",
            Self::Harbor => "Harbor",
            Self::Lamplight => "Lamplight",
            Self::MonoInk => "Mono ink",
        }
    }
}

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

/// Interface language. `System` follows the process locale and falls back to English.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Hash)]
#[serde(rename_all = "kebab-case")]
pub enum Language {
    #[default]
    System,
    En,
    Es,
    Zh,
    Hi,
    Fr,
    Ar,
    Bn,
    Ru,
    Pt,
    Ur,
}

impl Language {
    /// The ten supported interface languages in speaker-count order.
    pub const ALL: [Self; 10] = [
        Self::En,
        Self::Zh,
        Self::Hi,
        Self::Es,
        Self::Fr,
        Self::Ar,
        Self::Bn,
        Self::Ru,
        Self::Pt,
        Self::Ur,
    ];

    /// Resolves `System` from `LC_ALL`, `LC_MESSAGES` or `LANG`, falling back to English.
    pub fn resolved(self) -> Self {
        match self {
            Self::System => {
                let tag = ["LC_ALL", "LC_MESSAGES", "LANG"]
                    .into_iter()
                    .find_map(|name| std::env::var(name).ok().filter(|value| !value.is_empty()))
                    .unwrap_or_default();
                Self::from_locale(&tag)
            }
            other => other,
        }
    }

    /// Maps a POSIX or BCP 47 locale tag such as `es_VE.UTF-8` to a supported language.
    pub fn from_locale(tag: &str) -> Self {
        let tag = tag.trim().to_ascii_lowercase();
        let primary = tag.split(['_', '-', '.', '@']).next().unwrap_or_default();
        match primary {
            "es" => Self::Es,
            "zh" => Self::Zh,
            "hi" => Self::Hi,
            "fr" => Self::Fr,
            "ar" => Self::Ar,
            "bn" => Self::Bn,
            "ru" => Self::Ru,
            "pt" => Self::Pt,
            "ur" => Self::Ur,
            _ => Self::En,
        }
    }

    /// Native name shown in the language selector.
    pub fn native_name(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::En => "English",
            Self::Es => "Español",
            Self::Zh => "中文",
            Self::Hi => "हिन्दी",
            Self::Fr => "Français",
            Self::Ar => "العربية",
            Self::Bn => "বাংলা",
            Self::Ru => "Русский",
            Self::Pt => "Português",
            Self::Ur => "اردو",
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
    /// Interface style; independent of light/dark mode and color palette.
    pub style: UiStyle,
    /// Color palette; each preset includes light and dark variants.
    pub palette: ColorPalette,
    /// Interface language; `System` follows the desktop locale.
    pub language: Language,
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
            style: UiStyle::PressingRoom,
            palette: ColorPalette::PressInk,
            language: Language::System,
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
        assert_eq!(settings.style, UiStyle::PressingRoom);
        assert_eq!(settings.palette, ColorPalette::PressInk);
        assert_eq!(settings.language, Language::System);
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
            style: UiStyle::Blueprint,
            palette: ColorPalette::Harbor,
            language: Language::Es,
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
        assert_eq!(loaded.style, UiStyle::PressingRoom);
        assert_eq!(loaded.palette, ColorPalette::PressInk);
        loaded.save(&mut store).unwrap();
        let saved = store.get_setting(SETTINGS_KEY).unwrap().unwrap();
        assert!(!saved.contains("font_scale"));
    }

    #[test]
    fn resolves_supported_locales_and_falls_back_to_english() {
        assert_eq!(Language::from_locale("es_VE.UTF-8"), Language::Es);
        assert_eq!(Language::from_locale("pt-BR"), Language::Pt);
        assert_eq!(Language::from_locale("zh_CN.UTF-8"), Language::Zh);
        assert_eq!(Language::from_locale("hi_IN"), Language::Hi);
        assert_eq!(Language::from_locale("fr_FR"), Language::Fr);
        assert_eq!(Language::from_locale("ar_EG.UTF-8"), Language::Ar);
        assert_eq!(Language::from_locale("bn_BD"), Language::Bn);
        assert_eq!(Language::from_locale("ru_RU"), Language::Ru);
        assert_eq!(Language::from_locale("ur_PK"), Language::Ur);
        assert_eq!(Language::from_locale("C"), Language::En);
        assert_eq!(Language::from_locale("en_US.UTF-8"), Language::En);
        assert_eq!(Language::from_locale(""), Language::En);
        assert_eq!(Language::Es.resolved(), Language::Es);
    }

    #[test]
    fn malformed_document_falls_back_to_defaults() {
        let mut store = Store::open_in_memory().unwrap();
        store.set_setting(SETTINGS_KEY, "{not json").unwrap();
        assert_eq!(Settings::load(&store).unwrap(), Settings::default());
    }
}
