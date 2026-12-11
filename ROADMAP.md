# Aurea Studio roadmap

**Status:** Phase 0 is implemented: `ai-core`, `mcp-kit` and a minimal CLI. The desktop app, Piper pipeline and EPUB/PDF import are specified, not built.

## Now

- [x] Repository contract: README, CI, templates, labels, branch protection, security policy.
- [x] Rust workspace with `ai-core`, `mcp-kit` and `aurea-studio`.
- [x] Provider registry and OpenAI-compatible/Anthropic/Gemini/mock adapters.
- [x] MCP stdio kit with a read-only default and a write guard.
- [x] Complete plan in `docs/plans/`.
- [ ] M1: core domain, SQLite and EPUB import.
- [ ] M2: Piper and FFmpeg pipeline for one chapter.
- [ ] M3: CLI conversion with resume.

## Next

- [ ] M4: GPUI shell, library and conversion views.
- [ ] M5: voices, settings and LAN export.
- [ ] M6: PDF import and sentence marks.
- [ ] M7: MCP tools and optional AI helpers.
- [ ] M8: packaging, README demo and signed artifacts.

## Later

- [ ] macOS and Windows builds.
- [ ] Bundled Piper voices and FFmpeg.
- [ ] Waveform preview and batch conversion.
- [ ] Auto-update.

## Out of scope for v1

- Cloud TTS, OCR for scanned PDFs, multi-device sync and mobile-only workflows.

The detailed milestones, risks and acceptance criteria are in [`docs/plans/03-aurea-studio.md`](docs/plans/03-aurea-studio.md) and [`docs/plans/04-roadmap.md`](docs/plans/04-roadmap.md).
