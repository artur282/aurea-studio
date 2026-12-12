# ADR 0013: Android/Áurea camelCase sidecar export

**Status:** accepted, 2026-12-11
**Context:** Áurea's read-along parser consumes per-chapter camelCase sidecars, while Aurea Studio writes one book-level marks file. The formats describe the same audio but use different times and offsets.

## Decision

- `aurea-studio export <book-id> --to <folder> --android-sidecars` writes `android/chapter_XXXXX.json` inside the bundle before the folder and zip are published. The desktop Export section has the same checkbox.
- The same export writes `android/audio/chapter_XXXXX.opus`, cut from `book.opus` at the mark boundaries with FFmpeg stream copy (`-c copy`). Áurea can then store one audio file per chapter without splitting Ogg on the phone.
- Each sidecar follows Áurea's contract: `chapter`, `durationMs`, `voice`, and `utterances` with `i`, `para`, `startMs`, `endMs`, `text`, `charStart`, `charEnd`.
- Times are relative to the chapter, not the book. The desktop marks stay absolute and are converted by subtracting `chapter.start_ms`.
- `charStart`/`charEnd` are UTF-16 code-unit offsets into the chapter text, where paragraphs are joined with `\n\n`. Because the SQLite model stores sentences without paragraph offsets, the exporter re-imports the stored source file and recomputes the ranges with `split_sentences_with_offsets`. It matches the recomputed sentence text against the marks and fails with a clear "re-import the book" error if they diverge.
- The export includes the sidecars in the folder and in the optional zip. The LAN server uses the same zip, so a one-time link carries them too.
- The Android application imports the bundle through its «Bundle de Áurea Studio» option: it reads `metadata.json`, `book.opus`, `book.marks.json` and `android/`, registers the book as ready and creates one completed chapter per audio file. Shipped in Áurea v1.5.5.

## Consequences

- The desktop can produce the exact sidecar shape Áurea already parses, without changing the book-level marks contract.
- Re-exporting after a source change is required; the exporter refuses mismatched sentence text instead of writing silently wrong offsets.
- Scanned PDFs re-run OCR during export when their text layer is absent; the source is kept in the library for exactly this reason.
- End-to-end import, duplicate detection and read-along were verified on the AVD with a desktop-exported zip in Áurea v1.5.5.
