# ADR 0026 — Pressing-room desktop UI/UX

- Status: accepted
- Date: 2026-12-14
- Issue: #38 (visual coverage in #37)

## Context

The Papel desktop shell (ADR 0016/0018) used the exact second-order "AI
editorial" combination: cream paper, a serif display face, terracotta
accents, rounded cards with identical hard shadows and an uppercase mono
eyebrow above every block. It reads as a template rather than a product
made for an audiobook workshop, and the aging `docs/demo` screenshots still
showed the earlier generic dark egui shell.

## Research notes (GitHub and primary references)

- `white638/distinctive-design` (`SKILL.md`, `references/ai-tells.md`,
  `references/aesthetics.md`): documents the "warm editorial" cliché
  (cream + serif + terracotta) and the "acid dark" / "broadsheet" traps.
  Its novelty budget keeps navigation and reading order conventional while
  spending distinctiveness on palette, typography and one signature device;
  every unusual element should map back to the subject. It also flags
  eyebrows/numbers repeated on every block and microcopy that explains the
  implementation instead of the task.
- `spacedriveapp/spaceui`: separates `@spacedrive/tokens` (raw and semantic
  color tokens) from primitives and app components. Takeaway: keep one
  semantic palette/token layer for both light and dark themes, then build
  app-specific painting/widgets on top instead of restyling generic cards.
- `readest/readest`: the reader chrome is compact and quiet so book content
  is the loudest thing on screen. Takeaway: the proofing desk must make the
  text sheet the hero, with tools in a ribbon around it.
- `artur282/aurea-studio` itself: the product is a local press that turns
  books into audio. The subject is a printing/pressing room: work orders,
  jackets, folios, tape meters and signal chains, not a generic dashboard.
- Blue Note / independent record sleeves and press-room job tickets: high
  contrast duotone color blocks, heavy grotesque titles, catalogue numbers,
  tight rules and asymmetric compositions.

## Decision

Adopt a **Pressing Room** identity as the desktop visual language. It keeps
the familiar top navigation, shelf-left/detail-right library and modal
proofing editor, and spends novelty on:

- **Palette**: cool newsprint (`#E7EAE3`), blue-black ink (`#0D1520`),
  ultramarine primary (`#1D3FD6`) and signal vermilion (`#F2552C`).
  Dark theme is blue-black stock with periwinkle primary and warm vermilion
  signal. The old cream/terracotta/moss pair is retired.
- **Typography**: Bricolage Grotesque ExtraBold for large masthead, screen
  titles and jackets; Literata only for reading prose and book excerpts;
  JetBrains Mono for labels, ledger data and controls. No repeated uppercase
  eyebrow per card.
- **Signature devices**:
  - procedural typographic **book jackets** seeded from each book's id
    (duotone palette + geometric motif + real title/author);
  - book detail laid out as a **production docket** with a numbered signal
    chain (voice → speed → press) and a mastering/export strip;
  - a dark **tape-meter footer** with segmented progress and live status;
  - the editor as a **proofing desk** with numbered chapter folios and a
    raised galley sheet;
  - Voices as a **casting directory**, Jobs as a **press log**, Settings as a
    **studio ledger** with a live type specimen.
- **Shape language**: square corners (0–2 px), ink rules, offset print-block
  edges only on primary actions and selected jackets. No pill navigation,
  no uniform rounded card grid, no blurred shadows.
- **UX**: direct import bar plus drag-and-drop EPUB/PDF, clearer hierarchy,
  compact microcopy, accessible labels on every input/button, minimum
  window size kept usable.

## Consequences

- Existing Papel tokens are renamed to semantic names (`primary`, `accent`,
  `on_primary`, `inverse_bg`, `inverse_ink`) in `crates/aurea-ui/src/theme.rs`.
- The Android app keeps its own Papel theme; the desktop no longer shares
  colors verbatim, only the bundled OFL fonts.
- `egui_kittest` image snapshots (issue #37) pin the redesigned screens and
  replace the stale demo screenshots.

## Follow-up — unslop pass (2026-12-17)

A light pass with the `unslop` and `unslop-anything` skills kept the
Pressing Room identity and tightened the craft rules:

- **Type floor and case**: no UI text below 12 px; sentence case for buttons,
  tabs, labels, status strings and headings. Uppercase is reserved for real
  codes (`EPUB`, `PDF`, `M4B`, `MP3`) and jacket catalog numbers. The
  wordmark is `áurea studio` as type, without a badge chip.
- **Signal ink**: in the light palette, accent-coloured text uses `#B83412`
  (at least 4.5:1 on paper and panel surfaces) while bright vermilion stays
  on fills, rules and selected jacket offsets. Focus rings use the same ink.
- **One data colour**: the waveform and empty-library jacket draw one series
  in one colour. Semantic dots stay only where text states the status.
- **Copy and states**: the empty state reads "Press your first audiobook";
  "Restore chapter" is enabled only when the selected chapter has source
  edits; duplicate shelf counts and the decorative footer phrase are gone
  (the app version replaces it).
- **Shape**: built-in egui controls (inputs, combos, sliders) share the square
  corners of the press widgets; selected jackets get a contrasting offset
  block on every jacket style, and hover gets a quiet outline.
