# Aurea Studio roadmap

**Status: M1–M4 are implemented, and the M7 MCP tool set works.** EPUB import, SQLite library, Piper/FFmpeg pipeline, sentence marks, resumable conversion, an egui/eframe desktop shell and an MCP stdio server are covered by tests. PDF, LAN export and packaging are specified, not built.

## Now

- [x] Repository contract: README, CI, templates, labels, branch protection, security policy.
- [x] Rust workspace with `ai-core`, `mcp-kit` and `aurea-studio`.
- [x] Provider registry and OpenAI-compatible/Anthropic/Gemini/mock adapters.
- [x] MCP stdio kit with a read-only default and a write guard.
- [x] Complete plan in `docs/plans/`.
- [x] M1: core domain, SQLite and EPUB import (issues #7; commits `feat(core)`, `feat(store)`, `feat(import)`).
- [x] M2: Piper and FFmpeg pipeline for one chapter (issue #8; commit `feat(tts)`; real FFmpeg Opus test gated by `AUREA_AUDIO_TESTS=1`).
- [x] M3: CLI conversion with resume (issue #9; commits `feat(cli)`; end-to-end CLI test with a resumed job).
- [x] M4: desktop shell with library, import, convert with progress/cancel, voices and jobs (issue #10). GPUI was rejected after the G4 probe; the shell uses egui/eframe 0.38 (ADR 0004).
- [x] M7 (partial): shared conversion pipeline and MCP tools `list_books`, `list_voices`, `job_status`, `convert_book` (issue #13; AI helpers pending).

## Next

- [ ] M5: voices and settings refinements plus LAN/USB export.
- [ ] M5: LAN/USB export and direct Áurea sidecar interop.
- [ ] M6: PDF import and sentence marks.
- [ ] M7: optional AI helpers (MCP tools already ship).
- [ ] M8: packaging, README demo and signed artifacts.

## Known gaps

- Real Piper synthesis is unverified on the development machine: the binary and voice packages are absent. Install `piper` and a voice folder to run the product path; the pipeline itself is tested with a fake synthesizer and real FFmpeg.
- `convert` cancel is “stop the process”; the next run recovers the job as paused and resumes. A UI cancel button arrives with M4.
- MCP `convert_book` blocks the stdio server while it runs; this is acceptable for a local single-user server in v1.
- G4: GPUI failed on stable (0.3.0 needs nightly; 0.2.2 breaks on `xattr`/libc). The shell uses egui/eframe on stable (ADR 0004); GPUI remains a future option that would touch only `aurea-ui`.
- The desktop shell has no automated visual test: model and services are tested, and visual QA is manual through `computer-use-linux`.

## Later

- [ ] macOS and Windows builds.
- [ ] Bundled Piper voices and FFmpeg.
- [ ] Waveform preview and batch conversion.
- [ ] Auto-update.

## Out of scope for v1

- Cloud TTS, OCR for scanned PDFs, multi-device sync and mobile-only workflows.

The detailed milestones, risks and acceptance criteria are in [`docs/plans/03-aurea-studio.md`](docs/plans/03-aurea-studio.md) and [`docs/plans/04-roadmap.md`](docs/plans/04-roadmap.md).