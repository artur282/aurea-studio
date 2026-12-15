# ADR 0016: Papel design in the desktop shell

**Status:** accepted, 2026-12-12
**Superseded for the desktop shell:** ADR 0026 replaces these desktop tokens and layout with the Pressing Room direction (2026-12-14).
**Context:** The Android app uses the "Papel" direction (warm paper, ink, forest green, terracotta, hard shadows, Bricolage/Literata/JetBrains Mono). The egui shell still used default widgets, gray text and blue/purple accents, so the two products looked unrelated.

## Decision

- Port the **actual** Android theme tokens from `ui/theme/Color.kt`, `Type.kt` and `Shapes.kt`, not the older amber "Dark Material" prototype. Light is the default; dark is "night paper" with the same accents.
- Bundle the three OFL font families used by Android (`bricolage_grotesque.ttf`, `literata.ttf`, `literata_italic.ttf`, `jetbrains_mono.ttf`) inside `aurea-ui` with their license files. Bricolage display, Literata body/quotes, JetBrains Mono for stamps, metadata and buttons.
- Map the visual grammar to egui:
  - 1.5 px ink/outline borders and 10 px corners.
  - Hard paper shadow with `blur: 0` and a 3 px offset.
  - Mono uppercase section stamps; serif italic authors; display headings.
  - Forest-green primary actions, terracotta accents, pill navigation chips.
  - Every page becomes a set of paper cards with a clear stamp/title hierarchy.
- Keep the existing layout (library split, detail cards, top navigation) and all actions. This is a visual redesign, not a workflow change.
- Apply the palette through egui's light and dark styles so the existing System/Light/Dark setting keeps working.

## Consequences

- The desktop and Android now share a recognizable identity without sharing UI code.
- The binary grows by about 2.4 MB of fonts.
- The old amber prototype in `pantallas/audilibros_dark_material/DESIGN.md` is not the source of truth; the Kotlin theme is.
- No business logic, CLI or bundle contract changes.
