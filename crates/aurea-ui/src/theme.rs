//! The "Pressing Room" visual language for Aurea Studio.
//!
//! Cool newsprint, blue-black ink, ultramarine ink and a signal vermilion,
//! with three typefaces: Bricolage Grotesque for display, Literata for
//! reading prose and JetBrains Mono for stamps, controls and metadata.

use std::sync::Arc;

use eframe::egui::{
    self, accesskit::Role, Color32, FontData, FontDefinitions, FontFamily, RichText, Stroke, Vec2,
};

/// One palette of the Pressing Room direction.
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

pub fn current_ui(context: &egui::Context) -> &'static Palette {
    palette(context.theme() == egui::Theme::Dark)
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

pub fn mono(text: impl Into<String>) -> RichText {
    RichText::new(text).family(mono_family()).size(12.0)
}

fn variable_font(bytes: &'static [u8]) -> Arc<FontData> {
    let mut data = FontData::from_static(bytes);
    data.tweak.coords = egui::epaint::text::VariationCoords::new([(b"wght", 400.0)]);
    Arc::new(data)
}

/// Installs the three families plus Noto fallbacks for every supported script once per context.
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
        .insert(heading_family(), with_fallbacks("bricolage"));
    fonts
        .families
        .insert(body_family(), with_fallbacks("literata"));
    fonts
        .families
        .insert(italic_family(), with_fallbacks("literata-italic"));
    fonts
        .families
        .insert(mono_family(), with_fallbacks("jetbrains"));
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
}

/// Applies the Pressing Room palette and spacing to both light and dark styles.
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
    visuals.hyperlink_color = palette.primary;
    visuals.selection.bg_fill = palette.primary;
    visuals.selection.stroke = Stroke::new(1.0, palette.on_primary);
    visuals.window_corner_radius = 0.into();
    visuals.menu_corner_radius = 0.into();
    visuals.window_stroke = Stroke::new(1.5, palette.border);
    visuals.window_shadow = egui::epaint::Shadow {
        offset: [4, 4],
        blur: 0,
        spread: 0,
        color: palette.shadow,
    };
    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [2, 2],
        blur: 0,
        spread: 0,
        color: palette.shadow,
    };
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
    visuals.widgets.active.bg_fill = palette.primary;
    visuals.widgets.active.weak_bg_fill = palette.primary;
    visuals.widgets.active.bg_stroke = Stroke::new(1.5, palette.border);
    visuals.widgets.active.fg_stroke = Stroke::new(1.5, palette.on_primary);
    visuals.widgets.open.bg_fill = palette.surface_high;
    visuals.widgets.open.weak_bg_fill = palette.surface_high;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, palette.border);
    visuals.widgets.noninteractive.corner_radius = 0.into();
    visuals.widgets.inactive.corner_radius = 0.into();
    visuals.widgets.hovered.corner_radius = 0.into();
    visuals.widgets.active.corner_radius = 0.into();
    visuals.widgets.open.corner_radius = 0.into();
    style.visuals = visuals;
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(12.0, 6.0);
    style.spacing.interact_size = Vec2::new(40.0, 34.0);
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
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.5, p.border))
        .corner_radius(0)
        .inner_margin(egui::Margin::same(PANEL_PAD as i8))
}

/// A quieter inset surface for strips and secondary zones.
pub fn inset_frame(ui: &egui::Ui) -> egui::Frame {
    let p = current(ui);
    egui::Frame::new()
        .fill(p.surface_low)
        .stroke(Stroke::new(1.0, p.outline))
        .corner_radius(0)
        .inner_margin(egui::Margin::symmetric(12, 8))
}

pub fn card_frame(ui: &egui::Ui) -> egui::Frame {
    panel_frame(ui)
}

pub fn flat_card_frame(ui: &egui::Ui) -> egui::Frame {
    inset_frame(ui)
}

/// The modal proofing-desk window: ink border, hard offset print block.
pub fn window_frame(p: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.5, p.border))
        .corner_radius(0)
        .inner_margin(egui::Margin::same(PANEL_PAD as i8))
        .shadow(egui::epaint::Shadow {
            offset: [4, 4],
            blur: 0,
            spread: 0,
            color: p.shadow,
        })
}

pub fn rule(ui: &mut egui::Ui) {
    let p = current(ui);
    let width = ui.available_width().max(1.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), egui::Sense::hover());
    ui.painter()
        .hline(rect.x_range(), rect.center().y, Stroke::new(1.0, p.border));
}

pub fn hairline(ui: &mut egui::Ui) {
    let p = current(ui);
    let width = ui.available_width().max(1.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), egui::Sense::hover());
    ui.painter()
        .hline(rect.x_range(), rect.center().y, Stroke::new(1.0, p.outline));
}

pub fn state_dot(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
    let square = egui::Rect::from_center_size(rect.center(), Vec2::splat(7.0));
    ui.painter().rect_filled(square, 0.0, color);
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
            ButtonKind::Primary | ButtonKind::Accent => 2.0,
            ButtonKind::Ghost | ButtonKind::Quiet => 0.0,
        };
        let total = face_size + Vec2::new(edge, edge);
        let sense = if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(total, sense);

        let (base_fill, base_text, base_border) = match self.kind {
            ButtonKind::Primary => (p.primary, p.on_primary, p.border),
            ButtonKind::Accent => (p.accent, p.on_accent, p.border),
            ButtonKind::Ghost => (p.surface, p.ink, p.border),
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
            painter.rect_filled(edge_rect, 0.0, p.border);
        }
        painter.rect_filled(face, 0.0, fill);
        if border != Color32::TRANSPARENT {
            painter.rect_stroke(
                face,
                0.0,
                Stroke::new(
                    if hovered && self.kind == ButtonKind::Ghost {
                        1.5
                    } else {
                        1.0
                    },
                    border,
                ),
                egui::StrokeKind::Inside,
            );
        }
        if response.has_focus() {
            painter.rect_stroke(
                face.expand(2.0),
                0.0,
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
        let fill = if self.selected {
            p.ink
        } else if hovered {
            p.surface_high
        } else {
            Color32::TRANSPARENT
        };
        let text_color = if !enabled {
            p.muted
        } else if self.selected {
            p.paper
        } else if hovered {
            p.primary
        } else {
            p.ink
        };
        let painter = ui.painter();
        if fill != Color32::TRANSPARENT {
            painter.rect_filled(rect, 0.0, fill);
        }
        if self.selected {
            let bar =
                egui::Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - 3.0), rect.max);
            painter.rect_filled(bar, 0.0, p.accent);
        }
        if response.has_focus() {
            painter.rect_stroke(
                rect.expand(2.0),
                0.0,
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
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width.max(24.0), height), egui::Sense::hover());
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, 0.0, track);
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
            0.0,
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
