# 0023 — Chapter restructuring and diff view

- Status: accepted
- Date: 2026-12-14

## Context

Imported chapter boundaries follow the source EPUB/PDF structure, which often
does not match how a listener wants the audiobook split. Users asked to merge,
split and reorder chapters and to review text changes before re-rendering.

## Decision

- `aurea_store` adds transactional operations: `reorder_chapters`,
  `merge_with_next` and `split_chapter`, with two-phase index updates to
  satisfy the unique `(book_id, index)` constraint.
- Merging keeps the first chapter's title and appends the next chapter's
  sentences; splitting creates a new chapter after it with a caller-provided
  title.
- `chapter_changes` returns the current title and edited sentences with their
  imported originals for a diff.
- The editor adds Up/Down, Merge next, Split here and a Changes pane; the CLI
  adds `chapters show|move|merge|split`.
- Chapter cache files are keyed by chapter id (not index) so reordering reuses
  cached audio and patches the chapter index in marks.

## Consequences

- Structural changes do not lose text overrides or voice assignments.
- Android sidecar export still compares against the source book; heavily
  restructured books should be exported as M4B/MP3 or re-imported.
