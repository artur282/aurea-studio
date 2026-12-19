# ADR 0030 — Interface styles and color palettes

- Status: accepted
- Date: 2026-12-19
- Issue: #45

## Context

The Pressing Room direction (ADR 0026) was a single fixed look: square
newsprint panels, Bricolage display, Literata prose, ultramarine primary and
vermilion signal. Users asked for three more interface styles and control
over the color palette without losing the existing look as the default.

egui 0.38 applies fonts and visuals per `Context`. Before this change the
font families were bound directly to Bricolage/Literata/JetBrains, corner
radii and shadows were hardcoded in the theme helpers, and buttons/tabs
painted one fixed treatment.

## Decision

Add two independent persisted settings to `Settings` in `aurea-pipeline`:

- **`UiStyle`** — `PressingRoom` (default), `ReadingRoom`, `TapeDeck`,
  `Blueprint`. It controls typography mapping, radii, border and shadow
  weight, spacing, button edges, tab treatment, progress-meter rounding and
  state-dot shape. It never decides colors.
- **`ColorPalette`** — `PressInk` (default), `Botanical`, `Harbor`,
  `Lamplight`, `MonoInk`. Each preset provides a hand-tuned light and dark
  variant of every semantic palette token. It never decides shape or type.

`Theme` remains System/Light/Dark and selects the light or dark variant of
the chosen palette. Missing fields in older stored settings fall back to
Pressing Room and Press ink, so settings remain backward compatible.

### Styles

| Style | Display face | Shape and details |
| --- | --- | --- |
| Pressing Room | Bricolage Grotesque | Square panels, 1.5 px ink rules, hard offset print edges on primary buttons, inverted ink tabs with a vermilion underline bar. |
| Reading Room | Literata | Soft 7–10 px rounded surfaces, quiet outline borders and a blurred low-alpha shadow, rounded buttons without an offset edge, underlined tabs, circular status dots and rounded meter segments. |
| Tape Deck | Bricolage Grotesque | Dense spacing, 4 px corners, heavy 2 px panel and rule strokes, 1 px button edges, accent-filled tabs, squared 1 px meter segments. |
| Blueprint | JetBrains Mono | Square monospaced headings, 1 px ink frames, no shadows, flat buttons (no offset block), boxed outlined tabs with primary-filled selection, square meters and dots. |

All styles keep the same screen layout and readable 12 px minimum labels;
only the visual system changes. Fonts are mapped through four semantic
aliases (`Display`, `Body`, `Italic`, `Mono`) so every existing
`theme::display/body/mono` and `heading_family/mono_family/...` call
follows the selected style. Changing style reinstalls the egui font
definitions; changing only the palette updates styles without rebuilding the
font atlas.

### Palettes

- **Press ink** — the original cool newsprint, blue-black ink, ultramarine
  primary and signal vermilion.
- **Botanical** — pale sage paper, forest green primary and warm amber
  accent.
- **Harbor** — misty blue paper/surface, cobalt primary and buoy orange
  accent.
- **Lamplight** — warm bone paper, umber ink, teal primary and ochre accent.
- **Mono ink** — high-contrast newsprint monochrome with a single signal red
  accent.

Every preset and mode is covered by a contrast test for body, muted,
accent-text, primary-button, accent-button, status and inverse combinations.
Generated procedural book jackets keep their fixed cover-art colors so a
book stays recognizable across themes; the selected-jacket offset follows
the active palette's primary/accent contrast.

### Settings and localization

Settings > Appearance is the first panel so discovery is immediate. It now
contains:

- Theme tabs (System, Light, Dark).
- Style tabs for the four styles.
- Palette chips with four-stripe preview swatches and accessible button
  labels for the five palettes.
- The existing interface-language selector and a note that appearance
  changes preview immediately while Save settings persists them.

Style and palette changes apply live on the next frame. Restore defaults
returns to Pressing Room and Press ink. The new labels and note are
translated into all ten supported languages (ADR 0029), including the
right-to-left visual order templates for Arabic and Urdu.

## Verification

- `aurea-pipeline` settings tests round-trip the new fields and verify
  legacy settings without them default to Pressing Room / Press ink.
- `aurea-ui` theme tests cover every palette in both modes for text
  contrast and assert every style has a distinct type/shape/tab identity.
- `egui_kittest` snapshots pin the three new styles, the Botanical palette
  and Blueprint + Harbor in dark mode: `library-reading-room.png`,
  `library-tape-deck.png`, `library-blueprint.png`,
  `library-botanical.png`, `library-blueprint-harbor-dark.png`. The
  Settings snapshot shows the new Appearance panel.
- An accessibility interaction test clicks every style and palette control
  in Settings and asserts the live-applied settings update.
- Localization tests cover all 255 keys across ten languages and bundled
  glyph coverage for the new strings.

## Consequences

- The layout is shared across styles; adding a fifth style means adding a
  `UiStyle` variant, a `StyleSpec` row, label translations and snapshots.
- Palettes are curated presets, not arbitrary color pickers; custom brand
  colors would be a separate setting with contrast validation.
- Style changes rebuild the font atlas once, which is fast enough for the
  settings live preview but not intended for animation.
- The generated book jackets remain fixed prints; only interface chrome,
  panels, controls and selected-cover offset react to the palette.
