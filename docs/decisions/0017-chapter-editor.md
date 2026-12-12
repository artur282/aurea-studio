# ADR 0017: Chapter editor and incremental re-render

**Status:** accepted, 2026-12-12
**Context:** Imported EPUB/PDF text is often imperfect: OCR mistakes, broken paragraphs, odd chapter titles. Editing the source file and re-importing loses the library entry, and a full re-conversion of a long book wastes hours of Piper work.

## Decision

- **Non-destructive overrides.** The store keeps the imported title and sentence text as the source of truth. Schema v2 adds `sentences.original_text` and `chapters.original_title`; edits live in the normal `text`/`title` columns with the original preserved. Restoring clears the override.
- A missing column migration checks `PRAGMA table_info` before `ALTER TABLE`, so v1 databases upgrade in place.
- The UI exposes an **EDIT TEXT** window: chapter list, edited markers, chapter title, per-sentence multiline editors, Save, Save & re-render, and Restore chapter. Saves use a writable store without crash recovery, so editing cannot pause a live conversion.
- **Persistent chapter cache.** Synthesized chapter audio and marks move out of the per-job temp directory into `temp/chapter-cache/<book>/<voice-speed-bitrate>/`. The cache survives a successful conversion; only the job work directory is cleaned.
- Each `job_chapters` row stores a SHA-256 `text_hash` over the chapter title, speed, bitrate and effective sentence texts. A chapter is reused only when the previous row is completed, the audio/marks files exist and the hash matches.
- A forced conversion reuses the latest completed job's chapter rows: unchanged chapters are copied into the new job as completed, edited chapters are synthesized again, and the final book/marks are reassembled in order.
- The cache key includes voice, speed and bitrate; changing any of them cannot reuse audio synthesized with different settings.
- Parallel synthesis (ADR from v1.8) is unchanged: workers only run `convert_chapter`; SQLite and progress stay on the main thread.

## Consequences

- Editing one sentence re-synthesizes only the affected chapter; the rest of a long book is reused.
- The original import remains untouched and restorable, including chapter titles.
- The editor currently edits text and titles only. Splitting/merging sentences, reordering/merging chapters and per-chapter voice settings remain future work.
- The persistent cache is derived data and can grow; deleting `temp/chapter-cache` is always safe.
- Marks and the Áurea bundle use the edited text; Android needs no format change.
