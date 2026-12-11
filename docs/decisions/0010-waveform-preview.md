# ADR 0010: Peak waveform previews from the final Opus

**Status:** accepted, 2026-12-11
**Context:** The desktop bundle has sentence marks, but the UI had no visual summary of the audio. A waveform is useful for spotting silence, clipping and uneven chapters without opening another player.

## Decision

- The pipeline decodes `book.opus` with the existing FFmpeg dependency to mono `f32le` at 8 kHz. It keeps the peak of every 100 ms window, applies a square-root scale for visibility and downsamples to 600 bars (configurable in the CLI).
- Generation is lazy and on demand: `aurea-studio waveform <book-id>` or the book-detail buttons. Conversion and export never wait for it and never depend on it.
- The result is cached as `book.waveform.json` beside the bundle with the cache version, duration, source size and source modification time. A newer `book.opus` invalidates the cache automatically; `--refresh` forces a rebuild.
- The CLI prints a text sparkline in human mode and the full bar array with `--json`. The egui book detail draws the same array as bars.
- Failures are reported as audio or missing-dependency errors and leave the bundle untouched. The cache is derived data and can be deleted at any time.

## Consequences

- FFmpeg remains the only decoder; no new Rust audio dependency is needed.
- A long book costs one decode pass when the waveform is first requested. The cache makes later opens instant.
- The preview is an amplitude envelope, not a playable waveform and not a substitute for the sentence marks.
- The UI has no playback cursor yet; the bars are a static preview.
