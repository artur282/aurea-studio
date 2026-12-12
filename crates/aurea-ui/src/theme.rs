//! The "Papel" visual language shared with the Áurea Android app.
//!
//! Warm paper, ink borders, hard offset shadows, forest green, terracotta and
//! three typefaces: Bricolage Grotesque for display, Literata for reading and
//! JetBrains Mono for stamps and metadata.

use std::sync::Arc;

use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, RichText, Stroke, Vec2};

/// One palette of the Papel direction.
pub struct Palette {
    pub paper: Color32,
    pub surface: Color32,
    pub surface_low: Color32,
    pub surface_high: Color32,
    pub ink: Color32,
    pub muted: Color32,
    pub green: Color32,
    pub on_green: Color32,
    pub terracotta: Color32,
    pub gold: Color32,
    pub border: Color32,
    pub outline: Color32,
    pub success: Color32,
    pub info: Color32,
    pub error: Color32,
    pub shadow: Color32,
}

pub const LIGHT: Palette = Palette {
    paper: Color32::from_rgb(0xEF, 0xE6, 0xD6),
    surface: Color32::from_rgb(0xFB, 0xF6, 0xEA),
    surface_low: Color32::from_rgb(0xF6, 0xEE, 0xDF),
    surface_high: Color32::from_rgb(0xE6, 0xDA, 0xC4),
    ink: Color32::from_rgb(0x1B, 0x17, 0x12),
    muted: Color32::from_rgb(0x6F, 0x63, 0x52),
    green: Color32::from_rgb(0x26, 0x45, 0x3A),
    on_green: Color32::from_rgb(0xF4, 0xED, 0xDD),
    terracotta: Color32::from_rgb(0xC0, 0x50, 0x2E),
    gold: Color32::from_rgb(0x8A, 0x6A, 0x00),
    border: Color32::from_rgb(0x1B, 0x17, 0x12),
    outline: Color32::from_rgb(0xC9, 0xBE, 0xA8),
    success: Color32::from_rgb(0x2E, 0x6B, 0x3E),
    info: Color32::from_rgb(0x1C, 0x5C, 0x8A),
    error: Color32::from_rgb(0xB3, 0x26, 0x1E),
    shadow: Color32::from_rgb(0x1B, 0x17, 0x12),
};

pub const DARK: Palette = Palette {
    paper: Color32::from_rgb(0x17, 0x13, 0x0F),
    surface: Color32::from_rgb(0x21, 0x1B, 0x15),
    surface_low: Color32::from_rgb(0x1D, 0x18, 0x12),
    surface_high: Color32::from_rgb(0x37, 0x2E, 0x24),
    ink: Color32::from_rgb(0xF1, 0xE7, 0xD8),
    muted: Color32::from_rgb(0xC4, 0xB6, 0xA1),
    green: Color32::from_rgb(0xB7, 0xD3, 0xAE),
    on_green: Color32::from_rgb(0x10, 0x25, 0x1C),
    terracotta: Color32::from_rgb(0xE8, 0xA0, 0x8A),
    gold: Color32::from_rgb(0xE8, 0xC1, 0x70),
    border: Color32::from_rgb(0x6B, 0x5D, 0x4A),
    outline: Color32::from_rgb(0x3D, 0x33, 0x27),
    success: Color32::from_rgb(0xA9, 0xD6, 0xA6),
    info: Color32::from_rgb(0x8C, 0xC4, 0xF0),
    error: Color32::from_rgb(0xFF, 0xB4, 0xAB),
    shadow: Color32::from_rgb(0x00, 0x00, 0x00),
};

pub fn palette(dark: bool) -> &'static Palette {
    if dark {
        &DARK
    } else {
        &LIGHT
    }
}

pub fn current(ui: &egui::Ui) -> &'static Palette {
    palette(ui.visuals().dark_mode)
}

pub fn heading_family() -> FontFamily {
    FontFamily::Name("Bricolage".into())
}

pub fn body_family() -> FontFamily {
    FontFamily::Name("Literata".into())
}

pub fn italic_family() -> FontFamily {
    FontFamily::Name("Literata Italic".into())
}

pub fn mono_family() -> FontFamily {
    FontFamily::Name("JetBrains Mono".into())
}

pub fn display(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).family(heading_family()).size(size)
}

pub fn body(text: impl Into<String>) -> RichText {
    RichText::new(text).family(body_family()).size(14.0)
}

pub fn italic(text: impl Into<String>) -> RichText {
    RichText::new(text).family(italic_family()).size(14.0)
}

pub fn mono(text: impl Into<String>) -> RichText {
    RichText::new(text).family(mono_family()).size(11.0)
}

pub fn stamp(text: impl Into<String>) -> RichText {
    mono(text.into().to_uppercase()).size(9.5)
}

/// Installs the three families once per context.
pub fn install_fonts(context: &egui::Context) {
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
    fonts
        .families
        .insert(heading_family(), vec!["bricolage".to_owned()]);
    fonts
        .families
        .insert(body_family(), vec!["literata".to_owned()]);
    fonts
        .families
        .insert(italic_family(), vec!["literata-italic".to_owned()]);
    fonts
        .families
        .insert(mono_family(), vec!["jetbrains".to_owned()]);
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "literata".to_owned());
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, "jetbrains".to_owned());
    context.set_fonts(fonts);
}

/// Applies the Papel palette and spacing to both light and dark styles.
pub fn apply(context: &egui::Context, dark: bool) {
    apply_style(context, egui::Theme::Light, false);
    apply_style(context, egui::Theme::Dark, true);
    context.set_theme(if dark {
        egui::ThemePreference::Dark
    } else {
        egui::ThemePreference::Light
    });
}

fn apply_style(context: &egui::Context, theme: egui::Theme, dark: bool) {
    let palette = palette(dark);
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
    visuals.hyperlink_color = palette.terracotta;
    visuals.selection.bg_fill = palette.green;
    visuals.selection.stroke = Stroke::new(1.0, palette.on_green);
    visuals.window_corner_radius = 10.into();
    visuals.menu_corner_radius = 8.into();
    visuals.widgets.noninteractive.bg_fill = palette.surface;
    visuals.widgets.noninteractive.weak_bg_fill = palette.paper;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette.outline);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, palette.ink);
    visuals.widgets.inactive.bg_fill = palette.surface_low;
    visuals.widgets.inactive.weak_bg_fill = palette.surface_low;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, palette.outline);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, palette.ink);
    visuals.widgets.hovered.bg_fill = palette.surface_high;
    visuals.widgets.hovered.weak_bg_fill = palette.surface_high;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.5, palette.border);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.5, palette.ink);
    visuals.widgets.active.bg_fill = palette.surface_high;
    visuals.widgets.active.weak_bg_fill = palette.surface_high;
    visuals.widgets.active.bg_stroke = Stroke::new(1.5, palette.green);
    visuals.widgets.active.fg_stroke = Stroke::new(1.5, palette.ink);
    visuals.widgets.open.bg_fill = palette.surface_high;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, palette.border);
    style.visuals = visuals;
    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    style.spacing.button_padding = Vec2::new(10.0, 5.0);
    style.spacing.interact_size = Vec2::new(38.0, 32.0);
    style.spacing.slider_width = 150.0;
    style.spacing.scroll = egui::style::ScrollStyle::solid();
    context.set_style_of(theme, style);
}

pub fn page_frame(p: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.paper)
        .inner_margin(egui::Margin::symmetric(20, 14))
}

pub fn card_frame(ui: &egui::Ui) -> egui::Frame {
    let p = current(ui);
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.5, p.border))
        .corner_radius(10)
        .inner_margin(egui::Margin::same(12))
        .shadow(egui::epaint::Shadow {
            offset: [2, 2],
            blur: 0,
            spread: 0,
            color: p.shadow,
        })
}

pub fn flat_card_frame(ui: &egui::Ui) -> egui::Frame {
    let p = current(ui);
    egui::Frame::new()
        .fill(p.surface_low)
        .stroke(Stroke::new(1.0, p.outline))
        .corner_radius(8)
        .inner_margin(egui::Margin::same(10))
}

/// A Papel button that forces its text color through the widget visuals.
///
/// egui 0.38 paints button text with the widget foreground stroke, so a color
/// inside RichText is ignored. A child scope with explicit fg strokes keeps the
/// paper/ink contrast correct for filled buttons.
pub struct PapelButton {
    text: String,
    fill: Color32,
    text_color: Color32,
    stroke: Stroke,
    corner_radius: u8,
    min_height: f32,
}

impl egui::Widget for PapelButton {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        let text = self.text;
        let fill = self.fill;
        let text_color = self.text_color;
        let stroke = self.stroke;
        let radius = self.corner_radius;
        let min_height = self.min_height;
        ui.scope(|ui| {
            let widgets = &mut ui.visuals_mut().widgets;
            for visuals in [
                &mut widgets.inactive,
                &mut widgets.hovered,
                &mut widgets.active,
                &mut widgets.open,
            ] {
                visuals.fg_stroke.color = text_color;
            }
            ui.add(
                egui::Button::new(mono(text))
                    .fill(fill)
                    .stroke(stroke)
                    .corner_radius(radius)
                    .min_size(Vec2::new(0.0, min_height)),
            )
        })
        .inner
    }
}

pub fn primary_button(p: &Palette, text: impl Into<String>) -> PapelButton {
    PapelButton {
        text: text.into(),
        fill: p.green,
        text_color: p.on_green,
        stroke: Stroke::new(1.5, p.border),
        corner_radius: 8,
        min_height: 34.0,
    }
}

pub fn accent_button(p: &Palette, text: impl Into<String>) -> PapelButton {
    PapelButton {
        text: text.into(),
        fill: p.terracotta,
        text_color: p.on_green,
        stroke: Stroke::new(1.5, p.border),
        corner_radius: 8,
        min_height: 34.0,
    }
}

pub fn ghost_button(p: &Palette, text: impl Into<String>) -> PapelButton {
    PapelButton {
        text: text.into(),
        fill: p.surface_low,
        text_color: p.ink,
        stroke: Stroke::new(1.0, p.border),
        corner_radius: 8,
        min_height: 30.0,
    }
}

pub fn nav_chip(p: &Palette, selected: bool, text: impl Into<String>) -> PapelButton {
    let (fill, text_color, stroke) = if selected {
        (p.green, p.on_green, Stroke::new(1.5, p.border))
    } else {
        (p.surface, p.ink, Stroke::new(1.0, p.outline))
    };
    PapelButton {
        text: text.into(),
        fill,
        text_color,
        stroke,
        corner_radius: 99,
        min_height: 30.0,
    }
}

pub fn dot(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
    ui.painter().circle_filled(rect.center(), 4.0, color);
}
