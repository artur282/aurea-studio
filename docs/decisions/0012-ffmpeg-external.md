# ADR 0012: FFmpeg stays an external dependency

**Status:** accepted, 2026-12-11
**Context:** Bundling FFmpeg would make the app self-contained, but the common static builds are GPL/LGPL binaries with their own redistribution obligations, codec patent surface and update cadence. The app is MIT and already requires Piper separately.

## Decision

- Do not bundle or redistribute FFmpeg in the Linux, macOS or Windows artifacts. The release and README keep it as a documented system dependency.
- Allow an explicit override through `AUREA_FFMPEG=/path/to/ffmpeg` (and `AUREA_PIPER` for Piper); a user who wants a static build can point the app at it without a rebuild.
- Keep FFmpeg detection in one place (`aurea-tts::find_binary`) so conversion, waveform generation and diagnostics share the same rules.
- Revisit bundling only with an LGPL build, a pinned version, checksums, license notices and a source offer that the project can maintain.

## Consequences

- The app remains small and MIT-licensed; users install FFmpeg with their package manager or point at a static binary.
- Conversion and waveform generation fail with exit code 5 and a clear message when FFmpeg is missing.
- A future self-contained build is a packaging decision, not an implicit promise of the current release.
