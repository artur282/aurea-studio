# ADR 0018: Compact and clarify the Papel workshop

**Status:** accepted, 2026-12-12
**Superseded for the desktop shell:** ADR 0026 replaces these desktop tokens and layout with the Pressing Room direction (2026-12-14).
**Context:** The first Papel implementation matched the Android visual language but stacked five large cards per book, duplicated the book count and import controls, hid most actions below the fold, and made sliders and button labels hard to read.

## Decision

- Reduce global spacing: 8×6 item spacing, 38×32 interact size, 20×14 page margin, 12 px card padding, 2 px hard shadow.
- Library: one header row with the library count and import path/action; a compact 300 px book list; one detail card. Remove the separate shelf-count and import cards.
- Book detail: one card with BOOK, CONVERT and conditional EXPORT/WAVEFORM sections. Export and waveform only appear once `book.opus` exists. The source path is a tooltip, not a visible row.
- Conversion: when a bundle exists the primary action becomes RE-RENDER BOOK and `force` is automatic, so the chapter editor reuses unchanged chapters. The overwrite checkbox is gone.
- Sliders: set a 150 px track and `trailing_fill(true)` so speed and UI scale show a visible value track.
- Buttons: `PapelButton` sets the widget `fg_stroke` in a scope before drawing, because egui 0.38 ignores RichText color for button text. Primary, accent, ghost and nav chips keep the Papel fill/stroke but get the intended cream/ink text.
- Themes: the Settings radio list becomes three Papel chips (SYSTEM/LIGHT/DARK).
- Voices: combine Piper status, installed voices and local folder; status uses separators; catalog buttons are `LOAD CACHED` and `FETCH LATEST` with tooltips.
- Jobs: compact rows with title, status, progress and an 8-character id tooltip instead of full UUID cards.

## Consequences

- The 1000×660 window shows the book header, conversion controls and export controls without scrolling in the normal case.
- Controls explain themselves through labels and tooltips instead of full paragraphs.
- No business logic changes: conversion, cache reuse, editor, export and signing behaviour are unchanged.
- The editor window keeps egui’s default title bar; it is functional but not yet themed like the main window.
