//! Visual styles and color palettes for Aurea Studio.
//!
//! The default "Pressing Room" style is a cool newsprint print shop with
//! Bricolage Grotesque display, Literata prose and JetBrains Mono stamps.
//! Three alternate styles change typography, radii, borders, spacing and
//! tab/button treatments; five curated palettes provide light and dark
//! variants independently of the style.

use std::sync::Arc;

use aurea_pipeline::{ColorPalette, UiStyle};
use eframe::egui::{
    self, accesskit::Role, Color32, FontData, FontDefinitions, FontFamily, RichText, Stroke, Vec2,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum TabTreatment {
    AccentBar,
    Underline,
    AccentFill,
    Boxed,
}

struct StyleSpec {
    display: &'static str,
    body: &'static str,
    italic: &'static str,
    mono: &'static str,
    window_radius: u8,
    panel_radius: u8,
    inset_radius: u8,
    widget_radius: u8,
    button_radius: u8,
    tab_radius: u8,
    panel_stroke: f32,
    window_stroke: f32,
    widget_stroke: f32,
    inset_stroke: f32,
    rule_width: f32,
    hairline_width: f32,
    button_edge: f32,
    button_width: f32,
    soft_borders: bool,
    quiet_rules: bool,
    shadow_offset: [i8; 2],
    shadow_blur: u8,
    shadow_alpha: u8,
    popup_offset: [i8; 2],
    popup_blur: u8,
    item_spacing: [f32; 2],
    button_padding: [f32; 2],
    interact_size: [f32; 2],
    tab: TabTreatment,
    tab_bar_height: f32,
    meter_radius: u8,
    round_dots: bool,
}

fn style_spec(style: UiStyle) -> StyleSpec {
    match style {
        UiStyle::PressingRoom => StyleSpec {
            display: "bricolage",
            body: "literata",
            italic: "literata-italic",
            mono: "jetbrains",
            window_radius: 0,
            panel_radius: 0,
            inset_radius: 0,
            widget_radius: 0,
            button_radius: 0,
            tab_radius: 0,
            panel_stroke: 1.5,
            window_stroke: 1.5,
            widget_stroke: 1.0,
            inset_stroke: 1.0,
            rule_width: 1.0,
            hairline_width: 1.0,
            button_edge: 2.0,
            button_width: 1.0,
            soft_borders: false,
            quiet_rules: false,
            shadow_offset: [4, 4],
            shadow_blur: 0,
            shadow_alpha: 255,
            popup_offset: [2, 2],
            popup_blur: 0,
            item_spacing: [8.0, 8.0],
            button_padding: [12.0, 6.0],
            interact_size: [40.0, 34.0],
            tab: TabTreatment::AccentBar,
            tab_bar_height: 3.0,
            meter_radius: 0,
            round_dots: false,
        },
        UiStyle::ReadingRoom => StyleSpec {
            display: "literata",
            body: "literata",
            italic: "literata-italic",
            mono: "jetbrains",
            window_radius: 10,
            panel_radius: 7,
            inset_radius: 5,
            widget_radius: 6,
            button_radius: 6,
            tab_radius: 5,
            panel_stroke: 1.0,
            window_stroke: 1.0,
            widget_stroke: 1.0,
            inset_stroke: 1.0,
            rule_width: 1.0,
            hairline_width: 1.0,
            button_edge: 0.0,
            button_width: 1.0,
            soft_borders: true,
            quiet_rules: true,
            shadow_offset: [0, 4],
            shadow_blur: 12,
            shadow_alpha: 44,
            popup_offset: [0, 3],
            popup_blur: 8,
            item_spacing: [9.0, 9.0],
            button_padding: [13.0, 6.0],
            interact_size: [42.0, 36.0],
            tab: TabTreatment::Underline,
            tab_bar_height: 2.0,
            meter_radius: 3,
            round_dots: true,
        },
        UiStyle::TapeDeck => StyleSpec {
            display: "bricolage",
            body: "literata",
            italic: "literata-italic",
            mono: "jetbrains",
            window_radius: 4,
            panel_radius: 4,
            inset_radius: 3,
            widget_radius: 3,
            button_radius: 3,
            tab_radius: 3,
            panel_stroke: 2.0,
            window_stroke: 2.0,
            widget_stroke: 1.5,
            inset_stroke: 1.0,
            rule_width: 2.0,
            hairline_width: 1.0,
            button_edge: 1.0,
            button_width: 1.5,
            soft_borders: false,
            quiet_rules: false,
            shadow_offset: [2, 2],
            shadow_blur: 0,
            shadow_alpha: 255,
            popup_offset: [1, 1],
            popup_blur: 0,
            item_spacing: [6.0, 6.0],
            button_padding: [11.0, 6.0],
            interact_size: [38.0, 32.0],
            tab: TabTreatment::AccentFill,
            tab_bar_height: 0.0,
            meter_radius: 1,
            round_dots: false,
        },
        UiStyle::Blueprint => StyleSpec {
            display: "jetbrains",
            body: "literata",
            italic: "literata-italic",
            mono: "jetbrains",
            window_radius: 0,
            panel_radius: 0,
            inset_radius: 0,
            widget_radius: 0,
            button_radius: 0,
            tab_radius: 0,
            panel_stroke: 1.0,
            window_stroke: 1.0,
            widget_stroke: 1.5,
            inset_stroke: 1.0,
            rule_width: 1.0,
            hairline_width: 1.0,
            button_edge: 0.0,
            button_width: 1.5,
            soft_borders: false,
            quiet_rules: false,
            shadow_offset: [0, 0],
            shadow_blur: 0,
            shadow_alpha: 0,
            popup_offset: [0, 0],
            popup_blur: 0,
            item_spacing: [7.0, 7.0],
            button_padding: [11.0, 6.0],
            interact_size: [38.0, 32.0],
            tab: TabTreatment::Boxed,
            tab_bar_height: 0.0,
            meter_radius: 0,
            round_dots: false,
        },
    }
}

#[derive(Clone, Copy)]
struct ActiveTheme {
    style: UiStyle,
    palette: ColorPalette,
}

const ACTIVE_THEME_KEY: &str = "aurea-active-theme";
const INSTALLED_FONTS_KEY: &str = "aurea-installed-fonts";

fn active_theme(context: &egui::Context) -> ActiveTheme {
    context
        .data(|data| data.get_temp::<ActiveTheme>(egui::Id::unique(ACTIVE_THEME_KEY)))
        .unwrap_or(ActiveTheme {
            style: UiStyle::PressingRoom,
            palette: ColorPalette::PressInk,
        })
}

/// The active interface style in this egui context.
pub fn style_of(context: &egui::Context) -> UiStyle {
    active_theme(context).style
}

/// The active color palette in this egui context.
pub fn color_palette_of(context: &egui::Context) -> ColorPalette {
    active_theme(context).palette
}

/// One complete semantic palette for a style and light/dark mode.
#[derive(Clone, Copy)]
pub struct Palette {
    pub paper: Color32,
    pub surface: Color32,
    pub surface_low: Color32,
    pub surface_high: Color32,
    pub ink: Color32,
    pub muted: Color32,
    pub primary: Color32,
    pub on_primary: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    /// High-contrast vermilion for accent-coloured text on light paper.
    pub accent_ink: Color32,
    pub warning: Color32,
    pub border: Color32,
    pub outline: Color32,
    pub success: Color32,
    pub info: Color32,
    pub error: Color32,
    pub shadow: Color32,
    pub inverse_bg: Color32,
    pub inverse_ink: Color32,
    pub inverse_muted: Color32,
}

pub const LIGHT: Palette = Palette {
    paper: Color32::from_rgb(0xE7, 0xEA, 0xE3),
    surface: Color32::from_rgb(0xF7, 0xF7, 0xF1),
    surface_low: Color32::from_rgb(0xDF, 0xE4, 0xDA),
    surface_high: Color32::from_rgb(0xCD, 0xD5, 0xC8),
    ink: Color32::from_rgb(0x0D, 0x15, 0x20),
    muted: Color32::from_rgb(0x56, 0x62, 0x6B),
    primary: Color32::from_rgb(0x1D, 0x3F, 0xD6),
    on_primary: Color32::from_rgb(0xF8, 0xF8, 0xF2),
    accent: Color32::from_rgb(0xF2, 0x55, 0x2C),
    on_accent: Color32::from_rgb(0x14, 0x0B, 0x07),
    accent_ink: Color32::from_rgb(0xB8, 0x34, 0x12),
    warning: Color32::from_rgb(0x94, 0x62, 0x00),
    border: Color32::from_rgb(0x0D, 0x15, 0x20),
    outline: Color32::from_rgb(0x9C, 0xA8, 0x9E),
    success: Color32::from_rgb(0x1F, 0x6E, 0x45),
    info: Color32::from_rgb(0x1D, 0x3F, 0xD6),
    error: Color32::from_rgb(0xB3, 0x26, 0x1E),
    shadow: Color32::from_rgb(0x0D, 0x15, 0x20),
    inverse_bg: Color32::from_rgb(0x0D, 0x15, 0x20),
    inverse_ink: Color32::from_rgb(0xF5, 0xF4, 0xEC),
    inverse_muted: Color32::from_rgb(0xA8, 0xB4, 0xBD),
};

pub const DARK: Palette = Palette {
    paper: Color32::from_rgb(0x0B, 0x11, 0x1C),
    surface: Color32::from_rgb(0x12, 0x1B, 0x2B),
    surface_low: Color32::from_rgb(0x0E, 0x16, 0x24),
    surface_high: Color32::from_rgb(0x1D, 0x2A, 0x40),
    ink: Color32::from_rgb(0xEE, 0xF1, 0xE7),
    muted: Color32::from_rgb(0x9D, 0xAA, 0xB4),
    primary: Color32::from_rgb(0x9D, 0xB2, 0xFF),
    on_primary: Color32::from_rgb(0x08, 0x11, 0x27),
    accent: Color32::from_rgb(0xFF, 0x84, 0x5E),
    on_accent: Color32::from_rgb(0x1A, 0x0B, 0x05),
    accent_ink: Color32::from_rgb(0xFF, 0x84, 0x5E),
    warning: Color32::from_rgb(0xF0, 0xC3, 0x6A),
    border: Color32::from_rgb(0x83, 0x93, 0xA6),
    outline: Color32::from_rgb(0x2C, 0x3C, 0x54),
    success: Color32::from_rgb(0x7C, 0xD9, 0xA2),
    info: Color32::from_rgb(0x9D, 0xB2, 0xFF),
    error: Color32::from_rgb(0xFF, 0x8B, 0x80),
    shadow: Color32::from_rgb(0x00, 0x00, 0x00),
    inverse_bg: Color32::from_rgb(0x1B, 0x26, 0x3B),
    inverse_ink: Color32::from_rgb(0xF4, 0xF5, 0xEF),
    inverse_muted: Color32::from_rgb(0xA9, 0xB6, 0xC3),
};

pub const BOTANICAL_LIGHT: Palette = Palette {
    paper: Color32::from_rgb(0xE8, 0xED, 0xE2),
    surface: Color32::from_rgb(0xF7, 0xF9, 0xF2),
    surface_low: Color32::from_rgb(0xDE, 0xE6, 0xD6),
    surface_high: Color32::from_rgb(0xCB, 0xD8, 0xBF),
    ink: Color32::from_rgb(0x12, 0x21, 0x18),
    muted: Color32::from_rgb(0x4F, 0x61, 0x53),
    primary: Color32::from_rgb(0x1F, 0x5A, 0x3A),
    on_primary: Color32::from_rgb(0xF6, 0xF9, 0xF1),
    accent: Color32::from_rgb(0xC7, 0x68, 0x1F),
    on_accent: Color32::from_rgb(0x1F, 0x10, 0x05),
    accent_ink: Color32::from_rgb(0x9E, 0x4B, 0x0E),
    warning: Color32::from_rgb(0x8A, 0x5A, 0x00),
    border: Color32::from_rgb(0x12, 0x21, 0x18),
    outline: Color32::from_rgb(0x8D, 0x9D, 0x86),
    success: Color32::from_rgb(0x23, 0x72, 0x3F),
    info: Color32::from_rgb(0x1F, 0x5A, 0x3A),
    error: Color32::from_rgb(0xA4, 0x26, 0x20),
    shadow: Color32::from_rgb(0x12, 0x21, 0x18),
    inverse_bg: Color32::from_rgb(0x12, 0x21, 0x18),
    inverse_ink: Color32::from_rgb(0xF4, 0xF7, 0xEE),
    inverse_muted: Color32::from_rgb(0xA5, 0xB7, 0xA9),
};

pub const BOTANICAL_DARK: Palette = Palette {
    paper: Color32::from_rgb(0x0B, 0x15, 0x10),
    surface: Color32::from_rgb(0x12, 0x20, 0x19),
    surface_low: Color32::from_rgb(0x0E, 0x19, 0x13),
    surface_high: Color32::from_rgb(0x1D, 0x31, 0x26),
    ink: Color32::from_rgb(0xEA, 0xF1, 0xE4),
    muted: Color32::from_rgb(0x9E, 0xB0, 0xA1),
    primary: Color32::from_rgb(0x8F, 0xD1, 0xA8),
    on_primary: Color32::from_rgb(0x06, 0x20, 0x14),
    accent: Color32::from_rgb(0xF0, 0xB3, 0x5E),
    on_accent: Color32::from_rgb(0x1F, 0x14, 0x05),
    accent_ink: Color32::from_rgb(0xF0, 0xB3, 0x5E),
    warning: Color32::from_rgb(0xF0, 0xC3, 0x6A),
    border: Color32::from_rgb(0x7E, 0x94, 0x84),
    outline: Color32::from_rgb(0x2D, 0x49, 0x38),
    success: Color32::from_rgb(0x7C, 0xD9, 0xA2),
    info: Color32::from_rgb(0x8F, 0xD1, 0xA8),
    error: Color32::from_rgb(0xFF, 0x8B, 0x80),
    shadow: Color32::from_rgb(0x00, 0x00, 0x00),
    inverse_bg: Color32::from_rgb(0x1C, 0x2C, 0x21),
    inverse_ink: Color32::from_rgb(0xF3, 0xF6, 0xEE),
    inverse_muted: Color32::from_rgb(0xA7, 0xB9, 0xAC),
};

pub const HARBOR_LIGHT: Palette = Palette {
    paper: Color32::from_rgb(0xE4, 0xEB, 0xF1),
    surface: Color32::from_rgb(0xF6, 0xF9, 0xFB),
    surface_low: Color32::from_rgb(0xD8, 0xE3, 0xEC),
    surface_high: Color32::from_rgb(0xC3, 0xD4, 0xE1),
    ink: Color32::from_rgb(0x0C, 0x1B, 0x27),
    muted: Color32::from_rgb(0x4D, 0x60, 0x70),
    primary: Color32::from_rgb(0x17, 0x5C, 0x8C),
    on_primary: Color32::from_rgb(0xF4, 0xFA, 0xFF),
    accent: Color32::from_rgb(0xE0, 0x63, 0x24),
    on_accent: Color32::from_rgb(0x1E, 0x0C, 0x04),
    accent_ink: Color32::from_rgb(0xA9, 0x47, 0x15),
    warning: Color32::from_rgb(0x8A, 0x5A, 0x00),
    border: Color32::from_rgb(0x0C, 0x1B, 0x27),
    outline: Color32::from_rgb(0x8D, 0xA2, 0xB2),
    success: Color32::from_rgb(0x1F, 0x70, 0x50),
    info: Color32::from_rgb(0x17, 0x5C, 0x8C),
    error: Color32::from_rgb(0xAE, 0x2A, 0x21),
    shadow: Color32::from_rgb(0x0C, 0x1B, 0x27),
    inverse_bg: Color32::from_rgb(0x0C, 0x1B, 0x27),
    inverse_ink: Color32::from_rgb(0xF2, 0xF7, 0xFA),
    inverse_muted: Color32::from_rgb(0xA6, 0xB9, 0xC7),
};

pub const HARBOR_DARK: Palette = Palette {
    paper: Color32::from_rgb(0x08, 0x13, 0x1C),
    surface: Color32::from_rgb(0x0E, 0x1C, 0x28),
    surface_low: Color32::from_rgb(0x0B, 0x17, 0x21),
    surface_high: Color32::from_rgb(0x1A, 0x2E, 0x3E),
    ink: Color32::from_rgb(0xE9, 0xF2, 0xF7),
    muted: Color32::from_rgb(0x9A, 0xAE, 0xBE),
    primary: Color32::from_rgb(0x7F, 0xC8, 0xF5),
    on_primary: Color32::from_rgb(0x05, 0x20, 0x33),
    accent: Color32::from_rgb(0xFF, 0xB4, 0x54),
    on_accent: Color32::from_rgb(0x20, 0x13, 0x05),
    accent_ink: Color32::from_rgb(0xFF, 0xB4, 0x54),
    warning: Color32::from_rgb(0xF0, 0xC3, 0x6A),
    border: Color32::from_rgb(0x7F, 0x9C, 0xAF),
    outline: Color32::from_rgb(0x2A, 0x44, 0x58),
    success: Color32::from_rgb(0x7C, 0xD9, 0xB0),
    info: Color32::from_rgb(0x7F, 0xC8, 0xF5),
    error: Color32::from_rgb(0xFF, 0x8B, 0x80),
    shadow: Color32::from_rgb(0x00, 0x00, 0x00),
    inverse_bg: Color32::from_rgb(0x18, 0x2A, 0x39),
    inverse_ink: Color32::from_rgb(0xF1, 0xF7, 0xFA),
    inverse_muted: Color32::from_rgb(0xA6, 0xBC, 0xCB),
};

pub const LAMPLIGHT_LIGHT: Palette = Palette {
    paper: Color32::from_rgb(0xEF, 0xE8, 0xD8),
    surface: Color32::from_rgb(0xFA, 0xF5, 0xE8),
    surface_low: Color32::from_rgb(0xE5, 0xDA, 0xC2),
    surface_high: Color32::from_rgb(0xD6, 0xC6, 0xA6),
    ink: Color32::from_rgb(0x28, 0x1F, 0x14),
    muted: Color32::from_rgb(0x6B, 0x5B, 0x47),
    primary: Color32::from_rgb(0x23, 0x5E, 0x63),
    on_primary: Color32::from_rgb(0xF5, 0xFB, 0xFA),
    accent: Color32::from_rgb(0xC2, 0x7A, 0x1E),
    on_accent: Color32::from_rgb(0x1F, 0x13, 0x04),
    accent_ink: Color32::from_rgb(0x7E, 0x47, 0x05),
    warning: Color32::from_rgb(0x8A, 0x5A, 0x00),
    border: Color32::from_rgb(0x28, 0x1F, 0x14),
    outline: Color32::from_rgb(0xA0, 0x90, 0x79),
    success: Color32::from_rgb(0x2C, 0x6B, 0x3F),
    info: Color32::from_rgb(0x23, 0x5E, 0x63),
    error: Color32::from_rgb(0xA4, 0x26, 0x20),
    shadow: Color32::from_rgb(0x28, 0x1F, 0x14),
    inverse_bg: Color32::from_rgb(0x28, 0x1F, 0x14),
    inverse_ink: Color32::from_rgb(0xFA, 0xF2, 0xE2),
    inverse_muted: Color32::from_rgb(0xBD, 0xAE, 0x98),
};

pub const LAMPLIGHT_DARK: Palette = Palette {
    paper: Color32::from_rgb(0x15, 0x11, 0x0C),
    surface: Color32::from_rgb(0x1F, 0x19, 0x13),
    surface_low: Color32::from_rgb(0x19, 0x14, 0x0E),
    surface_high: Color32::from_rgb(0x2F, 0x26, 0x1C),
    ink: Color32::from_rgb(0xF1, 0xE8, 0xD7),
    muted: Color32::from_rgb(0xB4, 0xA4, 0x8C),
    primary: Color32::from_rgb(0x8E, 0xCD, 0xD1),
    on_primary: Color32::from_rgb(0x06, 0x23, 0x26),
    accent: Color32::from_rgb(0xF0, 0xB3, 0x5E),
    on_accent: Color32::from_rgb(0x24, 0x16, 0x04),
    accent_ink: Color32::from_rgb(0xF0, 0xB3, 0x5E),
    warning: Color32::from_rgb(0xF0, 0xC3, 0x6A),
    border: Color32::from_rgb(0xA5, 0x92, 0x79),
    outline: Color32::from_rgb(0x4D, 0x3E, 0x2E),
    success: Color32::from_rgb(0x7C, 0xD9, 0xA2),
    info: Color32::from_rgb(0x8E, 0xCD, 0xD1),
    error: Color32::from_rgb(0xFF, 0x8B, 0x80),
    shadow: Color32::from_rgb(0x00, 0x00, 0x00),
    inverse_bg: Color32::from_rgb(0x2C, 0x23, 0x18),
    inverse_ink: Color32::from_rgb(0xF6, 0xEE, 0xDD),
    inverse_muted: Color32::from_rgb(0xC0, 0xB2, 0x9B),
};

pub const MONO_INK_LIGHT: Palette = Palette {
    paper: Color32::from_rgb(0xF1, 0xF0, 0xEA),
    surface: Color32::from_rgb(0xFC, 0xFC, 0xF8),
    surface_low: Color32::from_rgb(0xE4, 0xE3, 0xDC),
    surface_high: Color32::from_rgb(0xD2, 0xD1, 0xC8),
    ink: Color32::from_rgb(0x14, 0x14, 0x14),
    muted: Color32::from_rgb(0x5C, 0x5C, 0x5C),
    primary: Color32::from_rgb(0x14, 0x14, 0x14),
    on_primary: Color32::from_rgb(0xFA, 0xFA, 0xF5),
    accent: Color32::from_rgb(0xC3, 0x28, 0x2C),
    on_accent: Color32::from_rgb(0xFF, 0xF5, 0xF2),
    accent_ink: Color32::from_rgb(0x9E, 0x1C, 0x20),
    warning: Color32::from_rgb(0x8A, 0x5A, 0x00),
    border: Color32::from_rgb(0x14, 0x14, 0x14),
    outline: Color32::from_rgb(0x9B, 0x9B, 0x95),
    success: Color32::from_rgb(0x22, 0x6B, 0x3D),
    info: Color32::from_rgb(0x14, 0x14, 0x14),
    error: Color32::from_rgb(0xA4, 0x26, 0x20),
    shadow: Color32::from_rgb(0x14, 0x14, 0x14),
    inverse_bg: Color32::from_rgb(0x14, 0x14, 0x14),
    inverse_ink: Color32::from_rgb(0xF8, 0xF8, 0xF2),
    inverse_muted: Color32::from_rgb(0xB5, 0xB5, 0xAE),
};

pub const MONO_INK_DARK: Palette = Palette {
    paper: Color32::from_rgb(0x0E, 0x0E, 0x0D),
    surface: Color32::from_rgb(0x17, 0x17, 0x16),
    surface_low: Color32::from_rgb(0x12, 0x12, 0x11),
    surface_high: Color32::from_rgb(0x29, 0x29, 0x27),
    ink: Color32::from_rgb(0xF1, 0xF0, 0xE8),
    muted: Color32::from_rgb(0xAB, 0xAA, 0xA4),
    primary: Color32::from_rgb(0xF1, 0xF0, 0xE8),
    on_primary: Color32::from_rgb(0x12, 0x12, 0x11),
    accent: Color32::from_rgb(0xFF, 0x63, 0x61),
    on_accent: Color32::from_rgb(0x20, 0x06, 0x06),
    accent_ink: Color32::from_rgb(0xFF, 0x81, 0x7D),
    warning: Color32::from_rgb(0xF0, 0xC3, 0x6A),
    border: Color32::from_rgb(0x9E, 0x9D, 0x97),
    outline: Color32::from_rgb(0x3E, 0x3D, 0x39),
    success: Color32::from_rgb(0x7C, 0xD9, 0xA2),
    info: Color32::from_rgb(0xF1, 0xF0, 0xE8),
    error: Color32::from_rgb(0xFF, 0x8B, 0x80),
    shadow: Color32::from_rgb(0x00, 0x00, 0x00),
    inverse_bg: Color32::from_rgb(0x29, 0x29, 0x27),
    inverse_ink: Color32::from_rgb(0xF8, 0xF7, 0xEE),
    inverse_muted: Color32::from_rgb(0xBE, 0xBD, 0xB5),
};

pub fn palette_for(preset: ColorPalette, dark: bool) -> &'static Palette {
    match (preset, dark) {
        (ColorPalette::PressInk, false) => &LIGHT,
        (ColorPalette::PressInk, true) => &DARK,
        (ColorPalette::Botanical, false) => &BOTANICAL_LIGHT,
        (ColorPalette::Botanical, true) => &BOTANICAL_DARK,
        (ColorPalette::Harbor, false) => &HARBOR_LIGHT,
        (ColorPalette::Harbor, true) => &HARBOR_DARK,
        (ColorPalette::Lamplight, false) => &LAMPLIGHT_LIGHT,
        (ColorPalette::Lamplight, true) => &LAMPLIGHT_DARK,
        (ColorPalette::MonoInk, false) => &MONO_INK_LIGHT,
        (ColorPalette::MonoInk, true) => &MONO_INK_DARK,
    }
}

pub fn palette(dark: bool) -> &'static Palette {
    palette_for(ColorPalette::PressInk, dark)
}

pub fn current(ui: &egui::Ui) -> &'static Palette {
    palette_for(active_theme(ui.ctx()).palette, ui.visuals().dark_mode)
}

pub fn current_ui(context: &egui::Context) -> &'static Palette {
    palette_for(
        active_theme(context).palette,
        context.theme() == egui::Theme::Dark,
    )
}

pub fn heading_family() -> FontFamily {
    FontFamily::Name("Display".into())
}

pub fn body_family() -> FontFamily {
    FontFamily::Name("Body".into())
}

pub fn italic_family() -> FontFamily {
    FontFamily::Name("Italic".into())
}

pub fn mono_family() -> FontFamily {
    FontFamily::Name("Mono".into())
}

pub fn display(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).family(heading_family()).size(size)
}

pub fn body(text: impl Into<String>) -> RichText {
    RichText::new(text).family(body_family()).size(14.0)
}

pub fn mono(text: impl Into<String>) -> RichText {
    RichText::new(text).family(mono_family()).size(12.0)
}

fn variable_font(bytes: &'static [u8]) -> Arc<FontData> {
    let mut data = FontData::from_static(bytes);
    data.tweak.coords = egui::epaint::text::VariationCoords::new([(b"wght", 400.0)]);
    Arc::new(data)
}

/// Installs the style's families plus Noto fallbacks for every supported script.
pub fn install_fonts(context: &egui::Context, style: UiStyle) {
    let spec = style_spec(style);
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "bricolage".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/bricolage_grotesque.ttf"
        ))),
    );
    fonts.font_data.insert(
        "literata".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/literata.ttf"
        ))),
    );
    fonts.font_data.insert(
        "literata-italic".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/literata_italic.ttf"
        ))),
    );
    fonts.font_data.insert(
        "jetbrains".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/jetbrains_mono.ttf"
        ))),
    );
    let noto = [
        (
            "noto-sans",
            include_bytes!("../assets/fonts/noto_sans.ttf").as_slice(),
        ),
        (
            "noto-sans-devanagari",
            include_bytes!("../assets/fonts/noto_sans_devanagari.ttf").as_slice(),
        ),
        (
            "noto-sans-bengali",
            include_bytes!("../assets/fonts/noto_sans_bengali.ttf").as_slice(),
        ),
        (
            "noto-sans-arabic",
            include_bytes!("../assets/fonts/noto_sans_arabic.ttf").as_slice(),
        ),
        (
            "noto-sans-sc",
            include_bytes!("../assets/fonts/noto_sans_sc.ttf").as_slice(),
        ),
    ];
    for (name, bytes) in noto {
        fonts
            .font_data
            .insert(name.to_owned(), variable_font(bytes));
    }
    let fallbacks = [
        "noto-sans",
        "noto-sans-devanagari",
        "noto-sans-bengali",
        "noto-sans-arabic",
        "noto-sans-sc",
    ];
    let with_fallbacks = |primary: &str| -> Vec<String> {
        std::iter::once(primary.to_owned())
            .chain(fallbacks.iter().map(|name| (*name).to_owned()))
            .collect()
    };
    fonts
        .families
        .insert(heading_family(), with_fallbacks(spec.display));
    fonts
        .families
        .insert(body_family(), with_fallbacks(spec.body));
    fonts
        .families
        .insert(italic_family(), with_fallbacks(spec.italic));
    fonts
        .families
        .insert(mono_family(), with_fallbacks(spec.mono));
    let proportional = fonts.families.entry(FontFamily::Proportional).or_default();
    proportional.insert(0, "literata".to_owned());
    for name in fallbacks {
        if !proportional.iter().any(|existing| existing == name) {
            proportional.push(name.to_owned());
        }
    }
    let monospace = fonts.families.entry(FontFamily::Monospace).or_default();
    monospace.insert(0, "jetbrains".to_owned());
    for name in fallbacks {
        if !monospace.iter().any(|existing| existing == name) {
            monospace.push(name.to_owned());
        }
    }
    context.set_fonts(fonts);
    context.data_mut(|data| {
        data.insert_temp(egui::Id::unique(INSTALLED_FONTS_KEY), style);
    });
}

/// Applies one style and color palette to both light and dark egui styles.
pub fn apply(context: &egui::Context, dark: bool, style: UiStyle, palette: ColorPalette) {
    let active = ActiveTheme { style, palette };
    context.data_mut(|data| {
        data.insert_temp(egui::Id::unique(ACTIVE_THEME_KEY), active);
    });
    let installed =
        context.data(|data| data.get_temp::<UiStyle>(egui::Id::unique(INSTALLED_FONTS_KEY)));
    if installed != Some(style) {
        install_fonts(context, style);
    }
    apply_style(context, egui::Theme::Light, false, style, palette);
    apply_style(context, egui::Theme::Dark, true, style, palette);
    context.set_theme(if dark {
        egui::ThemePreference::Dark
    } else {
        egui::ThemePreference::Light
    });
}

fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    if alpha == 255 {
        color
    } else {
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
    }
}

fn frame_border(spec: &StyleSpec, p: &Palette) -> Color32 {
    if spec.soft_borders {
        p.outline
    } else {
        p.border
    }
}

fn apply_style(
    context: &egui::Context,
    theme: egui::Theme,
    dark: bool,
    style: UiStyle,
    preset: ColorPalette,
) {
    let spec = style_spec(style);
    let palette = palette_for(preset, dark);
    let border = frame_border(&spec, palette);
    let mut style = (*context.style_of(theme)).clone();
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.panel_fill = palette.paper;
    visuals.window_fill = palette.surface;
    visuals.faint_bg_color = palette.surface_low;
    visuals.extreme_bg_color = palette.surface;
    visuals.override_text_color = Some(palette.ink);
    visuals.hyperlink_color = palette.primary;
    visuals.selection.bg_fill = palette.primary;
    visuals.selection.stroke = Stroke::new(1.0, palette.on_primary);
    let corner = egui::CornerRadius::same(spec.widget_radius);
    let hover_stroke = (spec.widget_stroke + 0.5).max(1.5);
    visuals.window_corner_radius = egui::CornerRadius::same(spec.window_radius);
    visuals.menu_corner_radius = egui::CornerRadius::same(spec.window_radius);
    visuals.window_stroke = Stroke::new(spec.window_stroke, border);
    visuals.window_shadow = egui::epaint::Shadow {
        offset: spec.shadow_offset,
        blur: spec.shadow_blur,
        spread: 0,
        color: with_alpha(palette.shadow, spec.shadow_alpha),
    };
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: spec.popup_offset,
        blur: spec.popup_blur,
        spread: 0,
        color: with_alpha(palette.shadow, spec.shadow_alpha),
    };
    visuals.widgets.noninteractive.bg_fill = palette.surface;
    visuals.widgets.noninteractive.weak_bg_fill = palette.paper;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(spec.widget_stroke, palette.outline);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, palette.ink);
    visuals.widgets.inactive.bg_fill = palette.surface_low;
    visuals.widgets.inactive.weak_bg_fill = palette.surface_low;
    visuals.widgets.inactive.bg_stroke = Stroke::new(spec.widget_stroke, palette.outline);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, palette.ink);
    visuals.widgets.hovered.bg_fill = palette.surface_high;
    visuals.widgets.hovered.weak_bg_fill = palette.surface_high;
    visuals.widgets.hovered.bg_stroke = Stroke::new(hover_stroke, palette.border);
    visuals.widgets.hovered.fg_stroke = Stroke::new(hover_stroke, palette.ink);
    visuals.widgets.active.bg_fill = palette.primary;
    visuals.widgets.active.weak_bg_fill = palette.primary;
    visuals.widgets.active.bg_stroke = Stroke::new(hover_stroke, palette.border);
    visuals.widgets.active.fg_stroke = Stroke::new(hover_stroke, palette.on_primary);
    visuals.widgets.open.bg_fill = palette.surface_high;
    visuals.widgets.open.weak_bg_fill = palette.surface_high;
    visuals.widgets.open.bg_stroke = Stroke::new(spec.widget_stroke, palette.border);
    visuals.widgets.noninteractive.corner_radius = corner;
    visuals.widgets.inactive.corner_radius = corner;
    visuals.widgets.hovered.corner_radius = corner;
    visuals.widgets.active.corner_radius = corner;
    visuals.widgets.open.corner_radius = corner;
    style.visuals = visuals;
    style.spacing.item_spacing = Vec2::from(spec.item_spacing);
    style.spacing.button_padding = Vec2::from(spec.button_padding);
    style.spacing.interact_size = Vec2::from(spec.interact_size);
    style.spacing.slider_width = 160.0;
    style.spacing.combo_width = 180.0;
    style.spacing.indent = 14.0;
    style.spacing.scroll = egui::style::ScrollStyle::solid();
    style.text_styles.insert(
        egui::TextStyle::Body,
        egui::FontId::new(14.0, body_family()),
    );
    style.text_styles.insert(
        egui::TextStyle::Button,
        egui::FontId::new(12.0, mono_family()),
    );
    style.text_styles.insert(
        egui::TextStyle::Small,
        egui::FontId::new(12.0, body_family()),
    );
    style.text_styles.insert(
        egui::TextStyle::Heading,
        egui::FontId::new(28.0, heading_family()),
    );
    style.text_styles.insert(
        egui::TextStyle::Monospace,
        egui::FontId::new(12.0, mono_family()),
    );
    context.set_style_of(theme, style);
}

/// Inner padding used by every paper panel. Keep panel width maths in sync.
pub const PANEL_PAD: f32 = 12.0;

pub fn page_frame(p: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.paper)
        .inner_margin(egui::Margin::symmetric(24, 12))
}

/// A crisp paper panel with an ink rule and square corners.
pub fn panel_frame(ui: &egui::Ui) -> egui::Frame {
    let p = current(ui);
    let spec = style_spec(style_of(ui.ctx()));
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(spec.panel_stroke, frame_border(&spec, p)))
        .corner_radius(egui::CornerRadius::same(spec.panel_radius))
        .inner_margin(egui::Margin::same(PANEL_PAD as i8))
}

/// A quieter inset surface for strips and secondary zones.
pub fn inset_frame(ui: &egui::Ui) -> egui::Frame {
    let p = current(ui);
    let spec = style_spec(style_of(ui.ctx()));
    egui::Frame::new()
        .fill(p.surface_low)
        .stroke(Stroke::new(spec.inset_stroke, p.outline))
        .corner_radius(egui::CornerRadius::same(spec.inset_radius))
        .inner_margin(egui::Margin::symmetric(12, 8))
}

pub fn card_frame(ui: &egui::Ui) -> egui::Frame {
    panel_frame(ui)
}

pub fn flat_card_frame(ui: &egui::Ui) -> egui::Frame {
    inset_frame(ui)
}

/// The modal proofing-desk window with the active style's border and shadow.
pub fn window_frame(context: &egui::Context, p: &Palette) -> egui::Frame {
    let spec = style_spec(style_of(context));
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(spec.window_stroke, frame_border(&spec, p)))
        .corner_radius(egui::CornerRadius::same(spec.window_radius))
        .inner_margin(egui::Margin::same(PANEL_PAD as i8))
        .shadow(egui::epaint::Shadow {
            offset: spec.shadow_offset,
            blur: spec.shadow_blur,
            spread: 0,
            color: with_alpha(p.shadow, spec.shadow_alpha),
        })
}

pub fn rule(ui: &mut egui::Ui) {
    let p = current(ui);
    let spec = style_spec(style_of(ui.ctx()));
    let width = ui.available_width().max(1.0);
    let color = if spec.quiet_rules {
        p.outline
    } else {
        p.border
    };
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, spec.rule_width), egui::Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        Stroke::new(spec.rule_width, color),
    );
}

pub fn hairline(ui: &mut egui::Ui) {
    let p = current(ui);
    let spec = style_spec(style_of(ui.ctx()));
    let width = ui.available_width().max(1.0);
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(width, spec.hairline_width), egui::Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        Stroke::new(spec.hairline_width, p.outline),
    );
}

pub fn state_dot(ui: &mut egui::Ui, color: Color32) {
    let spec = style_spec(style_of(ui.ctx()));
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
    if spec.round_dots {
        ui.painter().circle_filled(rect.center(), 3.5, color);
    } else {
        let square = egui::Rect::from_center_size(rect.center(), Vec2::splat(7.0));
        ui.painter().rect_filled(square, 0.0, color);
    }
}

pub fn dot(ui: &mut egui::Ui, color: Color32) {
    state_dot(ui, color);
}

fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ButtonKind {
    Primary,
    Accent,
    Ghost,
    Quiet,
}

/// A squared press-room button with an offset ink edge on the filled kinds.
struct PressButton {
    p: Palette,
    text: String,
    kind: ButtonKind,
    min_height: f32,
}

impl egui::Widget for PressButton {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        let p = self.p;
        let spec = style_spec(style_of(ui.ctx()));
        let enabled = ui.is_enabled();
        let label = self.text;
        let font = egui::FontId::new(12.0, mono_family());
        let measure = ui
            .painter()
            .layout_no_wrap(label.clone(), font.clone(), p.ink);
        let padding = Vec2::new(12.0, 7.0);
        let face_size = Vec2::new(
            measure.size().x + padding.x * 2.0,
            self.min_height.max(measure.size().y + padding.y * 2.0),
        );
        let edge = match self.kind {
            ButtonKind::Primary | ButtonKind::Accent => spec.button_edge,
            ButtonKind::Ghost | ButtonKind::Quiet => 0.0,
        };
        let radius = egui::CornerRadius::same(spec.button_radius);
        let focus_radius = egui::CornerRadius::same(if spec.button_radius == 0 {
            0
        } else {
            spec.button_radius + 2
        });
        let total = face_size + Vec2::new(edge, edge);
        let sense = if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(total, sense);

        let soft_ghost = if spec.soft_borders {
            p.outline
        } else {
            p.border
        };
        let (base_fill, base_text, base_border) = match self.kind {
            ButtonKind::Primary => (p.primary, p.on_primary, p.border),
            ButtonKind::Accent => (p.accent, p.on_accent, p.border),
            ButtonKind::Ghost => (p.surface, p.ink, soft_ghost),
            ButtonKind::Quiet => (Color32::TRANSPARENT, p.ink, Color32::TRANSPARENT),
        };
        let hovered = enabled && response.hovered();
        let pressed = enabled && response.is_pointer_button_down_on();
        let fill = if !enabled {
            p.surface_low
        } else if self.kind == ButtonKind::Quiet {
            if hovered {
                p.surface_high
            } else {
                Color32::TRANSPARENT
            }
        } else if self.kind == ButtonKind::Ghost {
            if hovered {
                p.surface_high
            } else {
                base_fill
            }
        } else if hovered {
            blend(base_fill, Color32::WHITE, 0.16)
        } else {
            base_fill
        };
        let text_color = if !enabled {
            p.muted
        } else if self.kind == ButtonKind::Quiet && hovered {
            p.primary
        } else {
            base_text
        };
        let border = if !enabled { p.outline } else { base_border };
        let shift = if pressed && edge > 0.0 { 1.0 } else { 0.0 };
        let face = egui::Rect::from_min_size(rect.min + Vec2::splat(shift), face_size);
        let painter = ui.painter();
        if edge > 0.0 && enabled {
            let edge_rect = egui::Rect::from_min_size(rect.min + Vec2::new(edge, edge), face_size);
            painter.rect_filled(edge_rect, radius, p.border);
        }
        painter.rect_filled(face, radius, fill);
        if border != Color32::TRANSPARENT {
            let stroke_width = if hovered && self.kind == ButtonKind::Ghost {
                (spec.button_width + 0.5).max(1.5)
            } else {
                spec.button_width
            };
            painter.rect_stroke(
                face,
                radius,
                Stroke::new(stroke_width, border),
                egui::StrokeKind::Inside,
            );
        }
        if response.has_focus() {
            painter.rect_stroke(
                face.expand(2.0),
                focus_radius,
                Stroke::new(1.5, p.accent_ink),
                egui::StrokeKind::Outside,
            );
        }
        let galley = painter.layout_no_wrap(label.clone(), font, text_color);
        let text_pos = face.center() - galley.size() / 2.0;
        painter.galley(text_pos, galley, text_color);

        let enabled_copy = enabled;
        response
            .widget_info(|| egui::WidgetInfo::labeled(Role::Button, enabled_copy, label.clone()));
        if enabled {
            response.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            response
        }
    }
}

pub fn primary_button(p: &Palette, text: impl Into<String>) -> impl egui::Widget {
    PressButton {
        p: *p,
        text: text.into(),
        kind: ButtonKind::Primary,
        min_height: 32.0,
    }
}

pub fn accent_button(p: &Palette, text: impl Into<String>) -> impl egui::Widget {
    PressButton {
        p: *p,
        text: text.into(),
        kind: ButtonKind::Accent,
        min_height: 32.0,
    }
}

pub fn ghost_button(p: &Palette, text: impl Into<String>) -> impl egui::Widget {
    PressButton {
        p: *p,
        text: text.into(),
        kind: ButtonKind::Ghost,
        min_height: 32.0,
    }
}

pub fn quiet_button(p: &Palette, text: impl Into<String>) -> impl egui::Widget {
    PressButton {
        p: *p,
        text: text.into(),
        kind: ButtonKind::Quiet,
        min_height: 28.0,
    }
}

/// A rectangular index tab. Selected tabs invert to ink with a signal bar.
struct NavTab {
    p: Palette,
    selected: bool,
    text: String,
    display_face: bool,
}

impl egui::Widget for NavTab {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        let p = self.p;
        let spec = style_spec(style_of(ui.ctx()));
        let enabled = ui.is_enabled();
        let label = self.text;
        let family = if self.display_face {
            heading_family()
        } else {
            mono_family()
        };
        let font = egui::FontId::new(if self.display_face { 16.0 } else { 12.0 }, family);
        let measure = ui
            .painter()
            .layout_no_wrap(label.clone(), font.clone(), p.ink);
        let padding = if self.display_face {
            Vec2::new(12.0, 7.0)
        } else {
            Vec2::new(14.0, 8.0)
        };
        let size = Vec2::new(
            measure.size().x + padding.x * 2.0,
            measure.size().y + padding.y * 2.0,
        )
        .max(Vec2::new(0.0, 32.0));
        let sense = if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(size, sense);
        let hovered = enabled && response.hovered();
        let radius = egui::CornerRadius::same(spec.tab_radius);
        let focus_radius = egui::CornerRadius::same(if spec.tab_radius == 0 {
            0
        } else {
            spec.tab_radius + 2
        });
        let (fill, text_color, bar) = match spec.tab {
            TabTreatment::AccentBar => (
                if self.selected {
                    p.ink
                } else if hovered {
                    p.surface_high
                } else {
                    Color32::TRANSPARENT
                },
                if !enabled {
                    p.muted
                } else if self.selected {
                    p.paper
                } else if hovered {
                    p.primary
                } else {
                    p.ink
                },
                self.selected.then_some(p.accent),
            ),
            TabTreatment::Underline => (
                if hovered && !self.selected {
                    p.surface_low
                } else {
                    Color32::TRANSPARENT
                },
                if !enabled {
                    p.muted
                } else if self.selected {
                    p.ink
                } else if hovered {
                    p.primary
                } else {
                    p.ink
                },
                self.selected.then_some(p.accent_ink),
            ),
            TabTreatment::AccentFill => (
                if self.selected {
                    p.accent
                } else if hovered {
                    p.surface_high
                } else {
                    Color32::TRANSPARENT
                },
                if !enabled {
                    p.muted
                } else if self.selected {
                    p.on_accent
                } else if hovered {
                    p.primary
                } else {
                    p.ink
                },
                None,
            ),
            TabTreatment::Boxed => (
                if self.selected {
                    p.primary
                } else if hovered {
                    p.surface_high
                } else {
                    Color32::TRANSPARENT
                },
                if !enabled {
                    p.muted
                } else if self.selected {
                    p.on_primary
                } else if hovered {
                    p.primary
                } else {
                    p.ink
                },
                None,
            ),
        };
        let painter = ui.painter();
        if fill != Color32::TRANSPARENT {
            painter.rect_filled(rect, radius, fill);
        }
        if let Some(color) = bar {
            if spec.tab_bar_height > 0.0 {
                let bar = egui::Rect::from_min_max(
                    egui::pos2(rect.left(), rect.bottom() - spec.tab_bar_height),
                    rect.max,
                );
                painter.rect_filled(bar, 0.0, color);
            }
        }
        match spec.tab {
            TabTreatment::AccentFill if self.selected => {
                painter.rect_stroke(
                    rect,
                    radius,
                    Stroke::new(1.0, p.border),
                    egui::StrokeKind::Inside,
                );
            }
            TabTreatment::Boxed => {
                painter.rect_stroke(
                    rect,
                    radius,
                    Stroke::new(
                        if self.selected { 1.5 } else { 1.0 },
                        if self.selected { p.border } else { p.outline },
                    ),
                    egui::StrokeKind::Inside,
                );
            }
            _ => {}
        }
        if response.has_focus() {
            painter.rect_stroke(
                rect.expand(2.0),
                focus_radius,
                Stroke::new(1.5, p.accent_ink),
                egui::StrokeKind::Outside,
            );
        }
        let galley = painter.layout_no_wrap(label.clone(), font, text_color);
        let text_pos = rect.center() - galley.size() / 2.0;
        painter.galley(text_pos, galley, text_color);
        let selected = self.selected;
        response.widget_info(|| {
            egui::WidgetInfo::selected(Role::Button, enabled, selected, label.clone())
        });
        if enabled {
            response.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            response
        }
    }
}

pub fn nav_tab(p: &Palette, selected: bool, text: impl Into<String>) -> impl egui::Widget {
    NavTab {
        p: *p,
        selected,
        text: text.into(),
        display_face: false,
    }
}

/// Big editorial section tab for screen-level switches (e.g. proofing panes).
pub fn section_tab(p: &Palette, selected: bool, text: impl Into<String>) -> impl egui::Widget {
    NavTab {
        p: *p,
        selected,
        text: text.into(),
        display_face: true,
    }
}

pub fn nav_chip(p: &Palette, selected: bool, text: impl Into<String>) -> impl egui::Widget {
    nav_tab(p, selected, text)
}

/// A clickable palette swatch with an accessible label for Settings.
pub fn palette_chip(
    ui: &mut egui::Ui,
    p: &Palette,
    preset: ColorPalette,
    selected: bool,
    label: &str,
) -> egui::Response {
    let enabled = ui.is_enabled();
    let dark = ui.visuals().dark_mode;
    let spec = style_spec(style_of(ui.ctx()));
    let preview = palette_for(preset, dark);
    let font = egui::FontId::new(12.0, mono_family());
    let measure = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), p.ink);
    let swatch = Vec2::new(38.0, 20.0);
    let pad = Vec2::new(10.0, 6.0);
    let gap = 8.0;
    let size = Vec2::new(
        pad.x * 2.0 + swatch.x + gap + measure.size().x,
        (measure.size().y + pad.y * 2.0).max(32.0),
    );
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let hovered = enabled && response.hovered();
    let radius = egui::CornerRadius::same(spec.button_radius);
    let fill = if selected {
        p.surface_high
    } else if hovered {
        p.surface_low
    } else {
        p.surface
    };
    let border_color = if selected { p.border } else { p.outline };
    let painter = ui.painter();
    painter.rect_filled(rect, radius, fill);
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(if selected { 1.5 } else { 1.0 }, border_color),
        egui::StrokeKind::Inside,
    );
    let swatch_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left() + pad.x, rect.center().y - swatch.y / 2.0),
        swatch,
    );
    let colors = [preview.paper, preview.ink, preview.primary, preview.accent];
    painter.rect_filled(swatch_rect, 0.0, preview.paper);
    let stripe = swatch_rect.width() / colors.len() as f32;
    for (index, color) in colors.iter().enumerate() {
        let left = swatch_rect.left() + index as f32 * stripe;
        let stripe_rect = egui::Rect::from_min_max(
            egui::pos2(left, swatch_rect.top()),
            egui::pos2(left + stripe, swatch_rect.bottom()),
        );
        painter.rect_filled(stripe_rect, 0.0, *color);
    }
    painter.rect_stroke(
        swatch_rect,
        0.0,
        Stroke::new(1.0, preview.border),
        egui::StrokeKind::Inside,
    );
    if response.has_focus() {
        let focus_radius = egui::CornerRadius::same(if spec.button_radius == 0 {
            0
        } else {
            spec.button_radius + 2
        });
        painter.rect_stroke(
            rect.expand(2.0),
            focus_radius,
            Stroke::new(1.5, p.accent_ink),
            egui::StrokeKind::Outside,
        );
    }
    let text_color = if enabled { p.ink } else { p.muted };
    let galley = painter.layout_no_wrap(label.to_owned(), font, text_color);
    let text_pos = egui::pos2(
        swatch_rect.right() + gap,
        rect.center().y - galley.size().y / 2.0,
    );
    painter.galley(text_pos, galley, text_color);
    response.widget_info(|| {
        egui::WidgetInfo::selected(Role::Button, enabled, selected, label.to_owned())
    });
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

/// A segmented tape-meter style progress indicator.
pub fn segmented_meter(
    ui: &mut egui::Ui,
    fraction: f32,
    width: f32,
    segments: usize,
    color: Color32,
    track: Color32,
) -> egui::Response {
    let segments = segments.max(1);
    let height = 10.0;
    let meter_radius = egui::CornerRadius::same(style_spec(style_of(ui.ctx())).meter_radius);
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width.max(24.0), height), egui::Sense::hover());
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, meter_radius, track);
    let gap = 2.0;
    let seg_width =
        ((rect.width() - gap * (segments.saturating_sub(1)) as f32) / segments as f32).max(1.0);
    let fraction = fraction.clamp(0.0, 1.0);
    for index in 0..segments {
        let left = rect.left() + index as f32 * (seg_width + gap);
        let seg = egui::Rect::from_min_size(
            egui::pos2(left, rect.top()),
            Vec2::new(seg_width, rect.height()),
        );
        let filled = (index as f32) < fraction * segments as f32;
        painter.rect_filled(
            seg,
            meter_radius,
            if filled {
                color
            } else {
                blend(track, color, 0.18)
            },
        );
    }
    let value = fraction;
    response.widget_info(|| {
        let mut info = egui::WidgetInfo::new(Role::ProgressIndicator);
        info.label = Some("Progress".to_owned());
        info.value = Some(f64::from(value));
        info
    });
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel(value: u8) -> f32 {
        let value = f32::from(value) / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    }

    fn luminance(color: Color32) -> f32 {
        0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let a = luminance(a);
        let b = luminance(b);
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn every_palette_and_mode_meets_text_contrast() {
        for preset in ColorPalette::ALL {
            for dark in [false, true] {
                let p = palette_for(preset, dark);
                let checks = [
                    ("ink/paper", p.ink, p.paper, 7.0),
                    ("ink/surface", p.ink, p.surface, 7.0),
                    ("muted/paper", p.muted, p.paper, 4.5),
                    ("muted/surface", p.muted, p.surface, 4.5),
                    ("accent_ink/paper", p.accent_ink, p.paper, 4.5),
                    ("accent_ink/surface", p.accent_ink, p.surface, 4.5),
                    ("primary/paper", p.primary, p.paper, 4.5),
                    ("primary/surface", p.primary, p.surface, 4.5),
                    ("on_primary/primary", p.on_primary, p.primary, 4.5),
                    ("on_accent/accent", p.on_accent, p.accent, 4.5),
                    ("success/surface", p.success, p.surface, 4.5),
                    ("warning/surface", p.warning, p.surface, 4.5),
                    ("error/surface", p.error, p.surface, 4.5),
                    ("inverse_ink/inverse_bg", p.inverse_ink, p.inverse_bg, 4.5),
                    (
                        "inverse_muted/inverse_bg",
                        p.inverse_muted,
                        p.inverse_bg,
                        4.5,
                    ),
                    ("border/paper", p.border, p.paper, 3.0),
                ];
                for (name, fg, bg, minimum) in checks {
                    let ratio = contrast(fg, bg);
                    assert!(
                        ratio >= minimum,
                        "{preset:?} dark={dark} {name} contrast {ratio:.2} < {minimum}"
                    );
                }
            }
        }
    }

    #[test]
    fn every_style_has_a_distinct_identity() {
        let specs: Vec<StyleSpec> = UiStyle::ALL.into_iter().map(style_spec).collect();
        for (index, spec) in specs.iter().enumerate() {
            for other in specs.iter().skip(index + 1) {
                assert!(
                    spec.display != other.display
                        || spec.panel_radius != other.panel_radius
                        || spec.button_edge != other.button_edge
                        || spec.tab != other.tab,
                    "styles must differ in type, shape or tab treatment"
                );
            }
        }
    }
}
