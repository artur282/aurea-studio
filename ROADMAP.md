# Aurea Studio roadmap

**Status: M1–M4 are implemented with real Piper, and the M7 MCP tool set works.** EPUB import, SQLite library, app-managed Piper and voice downloads, Piper/FFmpeg pipeline, sentence marks, resumable conversion, an egui/eframe desktop shell and an MCP stdio server are covered by tests. Real end-to-end audio was verified with app-downloaded Piper 1.2.0 and a Spanish voice. PDF, LAN export and packaging are specified, not built.

## Now

- [x] Repository contract: README, CI, templates, labels, branch protection, security policy.
- [x] Rust workspace with `ai-core`, `mcp-kit` and `aurea-studio`.
- [x] Provider registry and OpenAI-compatible/Anthropic/Gemini/mock adapters.
- [x] MCP stdio kit with a read-only default and a write guard.
- [x] Complete plan in `docs/plans/`.
- [x] M1: core domain, SQLite and EPUB import (issues #7; commits `feat(core)`, `feat(store)`, `feat(import)`).
- [x] M2: Piper and FFmpeg pipeline (issue #8; `feat(tts)`). Verified end-to-end with the app-managed Piper 1.2.0 and `es_ES-carlfm-x_low` downloaded from the public catalog: Ogg/Opus plus valid marks.
- [x] M3: CLI conversion with resume (issue #9; commits `feat(cli)`; end-to-end CLI test with a resumed job).
- [x] M4: desktop shell with library, import, convert with progress/cancel, voices and jobs (issue #10). GPUI was rejected after the G4 probe; the shell uses egui/eframe 0.38 (ADR 0004).
- [x] M7 (partial): shared conversion pipeline and MCP tools `list_books`, `list_voices`, `job_status`, `convert_book` (issue #13; AI helpers pending).
- [x] M5 (partial): public voice catalog, MD5-verified in-app voice downloads and the app-managed Piper runtime (`piper install`, `voices catalog`, `voices download`, ADR 0005).

## Next

- [ ] M5: voices and settings refinements plus LAN/USB export.
- [x] M5 (export): folder/zip bundle for USB and a one-time LAN download with token, expiry, QR and no traversal (ADR 0006).
- [ ] M5: full settings screen (folders, defaults, theme).
- [ ] M5: macOS/Windows Piper assets and voice download mapping.
- [ ] M6: PDF import and sentence marks.
- [ ] M7: optional AI helpers (MCP tools already ship).
- [ ] M8: packaging, README demo and signed artifacts.

## Known gaps

- Real Piper is verified through the app-managed runtime and catalog downloads. FFmpeg remains a system dependency (not downloaded).
- The desktop shell's full click-through is still manual; the model and services are covered by tests.
- The exported bundle is the desktop contract from the plan; the Android app does not import it yet.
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