# ADR 0029 — Interface localization

- Status: accepted
- Date: 2026-12-19
- Issue: #44

## Context

The desktop shell was English-only even though Aurea Studio is used mostly by
Spanish-speaking listeners and its audience is global. The requested scope is
the ten most spoken languages in the world: English, Mandarin Chinese, Hindi,
Spanish, French, Arabic, Bengali, Russian, Portuguese and Urdu.

## Decision

- Persist a `language` value in `Settings` (`aurea-pipeline`), defaulting to
  `system`. `Language::resolved()` reads `LC_ALL`, `LC_MESSAGES` and `LANG`
  in that order and maps the primary tag to one of the ten locales; unknown or
  missing tags fall back to English.
- Expose the language selector in **Settings > Appearance** with an automatic
  option showing the resolved locale and the ten native language names.
- Keep translations in `crates/aurea-ui/src/i18n.rs` keyed by the English
  source string. `t!` translates a literal and `tf!` fills placeholders.
  Missing keys fall back to English.
- Translate the shell's user-facing strings: header and navigation, library,
  empty and detail panels, voice catalog and previews, jobs, settings, update
  results, native dialog titles and filter labels, chapter editor, cover
  fallback ("Unknown author"), background task messages and conversion
  progress. Core/pipeline-generated error strings remain English.
- Because egui 0.38 lays out text left-to-right without bidi paragraph
  reordering, Arabic and Urdu templates are stored in visual left-to-right
  word order while keeping each RTL word logically ordered for HarfBuzz
  shaping; embedded LTR terms, numbers and placeholders stay intact.
  Placeholders are indexed (`{0}`, `{1}`, …) so `fill()` maps every argument
  back to its original slot after reordering. Application chrome stays LTR.
- Bundle OFL Noto fallback fonts in `crates/aurea-ui/assets/fonts` (Noto Sans,
  Noto Sans Devanagari, Noto Sans Bengali, Noto Sans Arabic and Noto Sans SC)
  and append them to every custom font family. The variable fonts are pinned
  to `wght = 400`, and their OFL license files live beside the existing fonts.

## Consequences

- The binary/package grows by roughly 21 MB of fonts so every script renders
  identically on Linux, macOS and Windows without relying on system fonts.
- UI snapshots pin English explicitly so CI and local runs with different
  `LANG` values produce identical baselines. The Settings snapshot gains the
  language row; four localized library snapshots (Spanish, Arabic, Chinese
  and Hindi) pin representative scripts and layouts.
- Tests assert every locale covers every key with matching placeholder counts,
  all custom font families cover every translated glyph, and all language
  scripts can render on the library screen.
