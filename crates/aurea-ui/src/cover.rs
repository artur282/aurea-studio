//! Procedural typographic book jackets.
//!
//! Each book gets a deterministic duotone sleeve seeded from its id: no
//! external cover assets are required, and the same book looks the same in
//! the shelf, the production docket and the visual snapshots.

use aurea_core::Book;
use eframe::egui::{self, Color32, FontId, Pos2, Rect, Response, Sense, Stroke, Vec2};

use crate::theme;

const INK: Color32 = Color32::from_rgb(0x0D, 0x15, 0x20);
const PAPER: Color32 = Color32::from_rgb(0xF5, 0xF4, 0xEC);

#[derive(Clone, Copy)]
struct CoverStyle {
    bg: Color32,
    fg: Color32,
    pop: Color32,
}

const BLUE: CoverStyle = CoverStyle {
    bg: Color32::from_rgb(0x1D, 0x3F, 0xD6),
    fg: PAPER,
    pop: Color32::from_rgb(0xF2, 0x55, 0x2C),
};
const ORANGE: CoverStyle = CoverStyle {
    bg: Color32::from_rgb(0xF2, 0x55, 0x2C),
    fg: INK,
    pop: INK,
};
const NIGHT: CoverStyle = CoverStyle {
    bg: INK,
    fg: PAPER,
    pop: Color32::from_rgb(0xF2, 0x55, 0x2C),
};
const CITRUS: CoverStyle = CoverStyle {
    bg: Color32::from_rgb(0xD6, 0xE2, 0x52),
    fg: INK,
    pop: Color32::from_rgb(0x1D, 0x3F, 0xD6),
};
const WHITE: CoverStyle = CoverStyle {
    bg: PAPER,
    fg: INK,
    pop: Color32::from_rgb(0x1D, 0x3F, 0xD6),
};

fn hash_text(text: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn seed_for(book: &Book) -> u64 {
    hash_text(&format!("{}|{}", book.id, book.title))
}

fn style_for(seed: u64) -> CoverStyle {
    match seed % 5 {
        0 => BLUE,
        1 => ORANGE,
        2 => NIGHT,
        3 => CITRUS,
        _ => WHITE,
    }
}

fn on_color(color: Color32) -> Color32 {
    let luminance =
        0.299 * f32::from(color.r()) + 0.587 * f32::from(color.g()) + 0.114 * f32::from(color.b());
    if luminance > 140.0 {
        INK
    } else {
        PAPER
    }
}

fn relative_luminance(color: Color32) -> f32 {
    let channel = |value: u8| {
        let v = f32::from(value) / 255.0;
        if v <= 0.039_28 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
}

fn contrast(a: Color32, b: Color32) -> f32 {
    let (high, low) = {
        let la = relative_luminance(a);
        let lb = relative_luminance(b);
        if la > lb {
            (la, lb)
        } else {
            (lb, la)
        }
    };
    (high + 0.05) / (low + 0.05)
}

/// Pick the offset print-block colour that stays visible on this jacket.
fn offset_for(style: CoverStyle, p: &theme::Palette) -> Color32 {
    if contrast(style.bg, p.primary) >= contrast(style.bg, p.accent) {
        p.primary
    } else {
        p.accent
    }
}

fn truncate(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{}…", collected.trim_end())
    } else {
        collected
    }
}

fn paint_cover(
    painter: &egui::Painter,
    face: Rect,
    book: &Book,
    index: usize,
    selected: bool,
    offset: Option<Color32>,
) {
    let seed = seed_for(book);
    let style = style_for(seed);
    let p = painter.with_clip_rect(face.expand(8.0));
    if let Some(offset_color) = offset {
        let block = face.translate(Vec2::new(3.0, 3.0));
        p.rect_filled(block, 0.0, offset_color);
    }
    p.rect_filled(face, 0.0, style.bg);

    let padding = (face.width() * 0.095).clamp(6.0, 16.0);
    let inner = face.shrink(padding);
    let band_height = (face.height() * 0.24).clamp(20.0, 50.0);
    let band = Rect::from_min_max(
        Pos2::new(face.left(), face.bottom() - band_height),
        face.max,
    );
    let band_ink = on_color(style.pop);
    painter
        .with_clip_rect(band)
        .rect_filled(band, 0.0, style.pop);

    let motif = (seed / 5) % 4;
    let motif_rect = Rect::from_min_max(
        Pos2::new(band.left() + band.width() * 0.56, band.top()),
        band.max,
    );
    let motif_painter = painter.with_clip_rect(motif_rect);
    match motif {
        0 => {
            let center = Pos2::new(motif_rect.right(), motif_rect.center().y);
            let radius = band_height * 0.55;
            for ring in 1..=3 {
                motif_painter.circle_stroke(
                    center,
                    radius * ring as f32 / 2.4,
                    Stroke::new((band_height * 0.08).clamp(1.5, 3.5), band_ink),
                );
            }
        }
        1 => {
            for line in 0..5 {
                let height = band_height * (0.28 + ((line * 37) % 60) as f32 / 100.0);
                let width = (band.width() * 0.055).clamp(3.0, 8.0);
                let left =
                    motif_rect.left() + motif_rect.width() * 0.14 + line as f32 * (width + 5.0);
                let bar = Rect::from_min_max(
                    Pos2::new(left, band.bottom() - height),
                    Pos2::new(left + width, band.bottom()),
                );
                if bar.right() <= motif_rect.right() {
                    motif_painter.rect_filled(bar, 0.0, band_ink);
                }
            }
        }
        2 => {
            let cell = (band_height * 0.34).clamp(5.0, 12.0);
            for row in 0..2 {
                for col in 0..3 {
                    if (row + col) % 2 == 0 {
                        let pos = Pos2::new(
                            motif_rect.left()
                                + motif_rect.width() * 0.16
                                + col as f32 * (cell + 4.0),
                            band.top()
                                + (band_height - cell * 2.0 - 4.0) / 2.0
                                + row as f32 * (cell + 4.0),
                        );
                        motif_painter.rect_filled(
                            Rect::from_min_size(pos, Vec2::splat(cell)),
                            0.0,
                            band_ink,
                        );
                    }
                }
            }
        }
        _ => {
            let center = band.center();
            for offset in [0.0_f32, 0.34, 0.68] {
                motif_painter.circle_filled(
                    Pos2::new(
                        motif_rect.right() - 10.0 - offset * motif_rect.width() * 0.42,
                        center.y,
                    ),
                    (band_height * 0.11).clamp(2.0, 5.0),
                    band_ink,
                );
            }
        }
    }

    let mono_size = (face.width() * 0.065).clamp(6.5, 10.0);
    let mono_font = FontId::new(mono_size, theme::mono_family());
    let catalog = format!("{:02}", index + 1);
    let catalog_galley = p.layout_no_wrap(catalog, mono_font.clone(), style.fg);
    p.galley(
        Pos2::new(inner.right() - catalog_galley.size().x, inner.top()),
        catalog_galley,
        style.fg,
    );
    let press_galley = p.layout_no_wrap("áurea".to_owned(), mono_font.clone(), style.fg);
    p.galley(inner.left_top(), press_galley, style.fg);
    let rule_y = inner.top() + mono_size + 5.0;
    p.hline(
        inner.x_range(),
        rule_y,
        Stroke::new((face.width() * 0.012).clamp(1.0, 2.0), style.pop),
    );

    let title_size = (face.width() * 0.155).clamp(11.0, 30.0);
    let title_font = FontId::new(title_size, theme::heading_family());
    let wrap = inner.width().max(20.0);
    let title_galley = p.layout(truncate(&book.title, 64), title_font, style.fg, wrap);
    let title_y = rule_y + 7.0;
    let title_bottom = band.top() - 3.0;
    let title_clip = Rect::from_min_max(
        Pos2::new(face.left(), title_y),
        Pos2::new(face.right(), title_bottom.max(title_y)),
    );
    let clipped = p.with_clip_rect(title_clip);
    clipped.galley(Pos2::new(inner.left(), title_y), title_galley, style.fg);

    let author = book
        .author
        .as_deref()
        .filter(|author| !author.trim().is_empty())
        .unwrap_or("Unknown author");
    let author_size = if face.width() > 140.0 { 12.0 } else { 8.5 };
    let author_font = FontId::new(author_size, theme::italic_family());
    let max_chars = if face.width() > 140.0 { 28 } else { 19 };
    let author_galley = p.layout_no_wrap(truncate(author, max_chars), author_font, band_ink);
    let author_y = band.top() + (band.height() - author_galley.size().y) / 2.0;
    let author_clip = Rect::from_min_max(
        Pos2::new(band.left() + padding, band.top()),
        Pos2::new(
            motif_rect.left().max(band.left() + padding + 24.0),
            band.bottom(),
        ),
    );
    painter.with_clip_rect(author_clip).galley(
        Pos2::new(band.left() + padding, author_y),
        author_galley,
        band_ink,
    );

    let outline = if selected { 2.5 } else { 1.5 };
    p.rect_stroke(
        face,
        0.0,
        Stroke::new(outline, INK),
        egui::StrokeKind::Inside,
    );
}

/// Draws a clickable procedural jacket. The returned response covers the
/// jacket plus its small print-offset block when selected.
pub fn book_cover(
    ui: &mut egui::Ui,
    book: &Book,
    index: usize,
    size: Vec2,
    selected: bool,
) -> Response {
    let extra = if selected { 3.0 } else { 0.0 };
    let (rect, response) = ui.allocate_exact_size(size + Vec2::splat(extra), Sense::click());
    let face = Rect::from_min_size(rect.min, size);
    let p = theme::current(ui);
    let style = style_for(seed_for(book));
    let offset = selected.then(|| offset_for(style, p));
    paint_cover(ui.painter(), face, book, index, selected, offset);
    if !selected && response.hovered() {
        ui.painter().rect_stroke(
            face.expand(1.5),
            0.0,
            egui::Stroke::new(1.5, offset_for(style, p)),
            egui::StrokeKind::Outside,
        );
    }
    let title = book.title.clone();
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::accesskit::Role::Button,
            ui.is_enabled(),
            selected,
            title.clone(),
        )
    });
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Draws a non-interactive jacket for the production docket.
pub fn book_jacket(ui: &mut egui::Ui, book: &Book, index: usize, size: Vec2) -> Response {
    let extra = 4.0;
    let (rect, response) = ui.allocate_exact_size(size + Vec2::splat(extra), Sense::hover());
    let face = Rect::from_min_size(rect.min, size);
    let p = theme::current(ui);
    let offset = Some(offset_for(style_for(seed_for(book)), p));
    paint_cover(ui.painter(), face, book, index, true, offset);
    response
}
