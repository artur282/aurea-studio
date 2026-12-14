# 0022 — Pronunciations dictionary

- Status: accepted
- Date: 2026-12-14

## Context

Piper sometimes mispronounces proper nouns and invented names. Users need a way
to correct the spoken form without changing what readers see in marks or text.

## Decision

- Schema v4 adds a per-book `pronunciations` table with unique
  `(book_id, pattern)` and a replacement.
- `aurea_core::text::apply_pronunciations` rewrites spoken text
  case-insensitively on whole words; longer patterns win and replacements keep
  their written casing.
- The pipeline applies the dictionary to each sentence's spoken text while
  marks keep the original visible text. Chapter cache hashes include the spoken
  text, so a dictionary change re-synthesizes only affected chapters.
- CLI: `pronounce list|set|remove`; the editor has a Pronunciation pane.

## Consequences

- No extra dependency: matching is deterministic literal word replacement.
- The dictionary is book-scoped; shared dictionaries across books can be added
  later without changing the storage shape.
