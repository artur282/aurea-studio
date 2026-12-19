# ADR 0028 — Remove the bottom status footer

- Status: accepted
- Date: 2026-12-19
- Issue: #42

## Context

The Pressing Room shell kept a full-width dark tape-meter footer at the
bottom of every screen. At rest it showed a status line (often a stale or
low-value message such as "Aurea Studio 1.13.0 is up to date") and the
version repeated at the right. The user asked twice to remove that bar: it
took vertical space and most of its content was noise.

## Decision

- Remove the bottom panel and its `footer` renderer entirely. The central
  page now extends to the bottom edge.
- Conversion feedback moves into the book detail's **Press run** panel for
  the book that owns the active run: while converting it shows the percent,
  segmented meter, current chapter message and Cancel; on completion it
  shows chapters/minutes and Open folder (or the error).
- Status messages (imports, scans, exports, errors, save confirmations) are
  shown in the existing top header in place of the "Local" label when
  non-empty, truncated with the full text on hover. Update check results are
  not duplicated there because Settings > Updates already renders them.
- The app version remains visible in the Settings > Updates panel.

## Consequences

- The shell loses the tape-meter footer named in ADR 0026; all visual
  snapshots change height/background accordingly.
- The bottom bar no longer consumes about 44 px on every screen, and no
  version or idle status is repeated outside Settings.
