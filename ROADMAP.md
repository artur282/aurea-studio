# Aurea Studio roadmap

**Status: M1–M8 complete on Linux, macOS and Windows (v1.15.2).** EPUB and text-PDF import, the SQLite library, app-managed Piper and voice downloads, the Piper/FFmpeg pipeline, sentence marks, resumable conversion, an egui/eframe desktop workshop with settings and export, an MCP stdio server, OS-keyring provider keys and Debian/AppImage/tarball packaging are implemented and covered by tests.

## Now

- [x] Repository contract: README, CI, templates, labels, branch protection, security policy.
- [x] Rust workspace with `ai-core`, `mcp-kit` and `aurea-studio`.
- [x] Provider registry and OpenAI-compatible/Anthropic/Gemini/mock adapters.
- [x] MCP stdio kit with a read-only default and a write guard.
- [x] Complete plan in `docs/plans/`.
- [x] M1: core domain, SQLite and EPUB import (issue #7).
- [x] M2: Piper and FFmpeg pipeline (issue #8). Verified end-to-end with app-managed Piper 1.2.0 and `es_ES-carlfm-x_low` downloaded from the public catalog.
- [x] M3: CLI conversion with resume (issue #9).
- [x] M4: desktop shell with library, import, convert with progress/cancel, voices and jobs (issue #10). GPUI was rejected after the G4 probe; the shell uses egui/eframe 0.38 (ADR 0004).
- [x] M5: voice catalog and downloads, app-managed Piper, USB/zip export, one-time LAN download and the full settings screen (issue #11; ADR 0005, ADR 0006).
- [x] M6: text-PDF import with page fallback chapters, PDF metadata and encrypted/scanned errors (issue #12; ADR 0007).
- [x] M7: MCP `list_books`, `list_voices`, `job_status`, `convert_book` and `export_to_device`; optional AI providers with OS-keyring keys (issue #13).
- [x] M8: release tarball, `.deb`, AppImage, CycloneDX SBOM, checksums and demo script (issue #14; ADR 0008).
- [x] Post-v1: OCR fallback for scanned PDFs through Poppler + Tesseract, with `--ocr-language`, `--no-ocr`, a real fixture and CI coverage (issue #17; ADR 0009).
- [x] Post-v1: batch conversion with a language filter, a parent output folder, per-book JSON results and skip-existing bundles (issue #18).
- [x] Post-v1: explicit update check against GitHub releases; it reports the URL and never downloads or installs (issue #19).
- [x] Post-v1: peak waveform preview generated from `book.opus` with FFmpeg, cached beside the bundle, exposed through the CLI and drawn in the desktop book detail (issue #20; ADR 0010).
- [x] Post-v1: unsigned macOS (Intel and Apple Silicon) and Windows binaries, native keyrings, cross-platform Piper assets and CI compile checks (ADR 0011).
- [x] Post-v1: FFmpeg packaging decision: keep it external and allow `AUREA_FFMPEG` overrides instead of bundling GPL builds (ADR 0012).
- [x] Post-v1: desktop export of Áurea camelCase sidecars with chapter-relative times and UTF-16 offsets (ADR 0013).
- [x] Post-v1: native macOS `.app`/`.dmg` and Windows Inno Setup installer, unsigned by default with optional Developer ID/notarization and Authenticode (issue #21; ADR 0014).
- [x] Post-v1: bundled public-domain `es_ES-carlfm-x_low` voice, verified at packaging time and installed on first start (issue #22; ADR 0015).
- [x] Post-v1: parallel Piper chapter synthesis with `AUREA_PIPER_JOBS` (1–8, default `min(4, CPU cores)`); ordered assembly and marks are unchanged (issue #26).
- [x] Post-v1: desktop shell redesigned with the Áurea Papel tokens, bundled OFL fonts, hard shadows and card/pill components (issue #23; ADR 0016).
- [x] Post-v1: chapter/sentence editor with non-destructive overrides, restore, persistent chapter cache and incremental re-render (issue #27; ADR 0017).
- [x] Post-v1: compact Papel UX, conditional actions, readable sliders/buttons and clearer voice/job controls (issue #28; ADR 0018).
- [x] Post-v1: shared Áurea app icon in the window, desktop entry, macOS bundle and Windows installer (issue #29; ADR 0019).
- [x] Post-v1: multi-voice casting per chapter, sentence and dialogue, with CLI `cast`, editor controls and cache-aware synthesis (issue #31; ADR 0020).
- [x] Post-v1: M4B and MP3 audiobook export with embedded chapters, metadata and cover, through CLI `export --format` and the desktop export card (issue #32; ADR 0021).
- [x] Post-v1: per-book pronunciation dictionary applied only to spoken text, with CLI `pronounce` and an editor pane (issue #33; ADR 0022).
- [x] Post-v1: chapter reorder, merge and split with an original-vs-current diff view, CLI `chapters` and editor controls (issue #34; ADR 0023).
- [x] Post-v1: background audio with sidechain ducking, CLI flags, editor settings and metadata, keeping chapter caches speech-only (issue #35; ADR 0024).
- [x] Post-v1: OCR for image-only pages in mixed PDFs while text pages stay untouched (issue #36; ADR 0025).
- [x] Post-v1: Pressing Room desktop UX/UI redesign with procedural book jackets, production-docket controls, proofing desk, casting directory, press log and studio ledger (issue #38; ADR 0026).
- [x] Post-v1: automated visual regression snapshots for the egui desktop shell, with accessibility checks and CI software-Vulkan support (issue #37).
- [x] Post-v1: document unsigned macOS as final; Developer ID/notarization is not planned (issue #39).
- [x] Post-v1: UI pass with native file/folder pickers and folder scan, real book covers, voice catalog preview and language filters, settings cleanup with folder pickers and verified self-update from GitHub releases (issue #41; ADR 0027).
- [x] Post-v1: remove the bottom status footer; conversion progress/cancel/done live in the Press run panel and status messages use the header (issue #42; ADR 0028).
- [x] Post-v1: fix folder-scan crash on EPUBs with multibyte words before punctuation and catch per-book import panics so a bad file is reported as failed instead of closing the app (issue #43).
- [x] Post-v1: desktop UI localized into the 10 most spoken languages with system locale detection and bundled Noto fallback fonts (issue #44; ADR 0029).
- [x] Post-v1: three additional interface styles (Reading Room, Tape Deck, Blueprint) and five selectable color palettes with live preview in Settings > Appearance (issue #45; ADR 0030).
- [x] Post-v1: fix Restart now after an in-place Linux self-update when the running executable has been replaced and reported as deleted (issue #46).
- [x] Post-v1: fix voice preview for newer Piper voices with `vowel_clusters` by generating a Piper 1.2.0-compatible sidecar config (issue #47).
- [x] Post-v1: remove downloaded voices from the Voices tab (with confirmation) and through `voices remove`, clearing their cached store row and default-voice reference (issue #48; ADR 0031).
- [x] Post-v1: sequential press queue with Pause/Resume/Retry, queued-item removal, resumable failed jobs, removable press-log entries and `jobs remove` (issue #49; ADR 0031).

## Next

- [x] Áurea Android bundle importer for the desktop export: Áurea v1.5.5 imports the zip as a ready book with per-chapter audio and sidecars (cross-repo, verified on the AVD).

## Known gaps

- The release artifacts target Ubuntu 24.04 (the CI runner glibc floor); older distributions need a source build.
- FFmpeg remains a system dependency; a static build can be selected with `AUREA_FFMPEG`.
- macOS builds are intentionally unsigned (Developer ID/notarization is not planned); the Windows installer uses a self-signed test certificate and still triggers SmartScreen.
- Self-update is explicit (Settings > Updates or `update install`) and verified with `SHA256SUMS`; it replaces the portable binary, AppImage path or macOS app bundle, while package-managed installs rely on their package manager when the binary is not writable.
- MCP `convert_book` blocks the stdio server while it runs; acceptable for a local single-user server in v1.
- PDF imports the text layer and OCR covers pages with no text layer, including image-only pages of mixed PDFs. Complex layouts may need manual chapter review.
- Android sidecar export still matches the imported source book, so heavily edited or restructured books should use M4B/MP3 export or a re-import.
- AI helpers are optional and exposed through the provider CLI (`providers`, `models`, `chat`); conversion never calls a model.

## Later

- [ ] Replace the self-signed Windows test certificate with a CA-issued Authenticode certificate.

## Out of scope for v1

- Cloud TTS, multi-device sync and mobile-only workflows.

The detailed milestones, risks and acceptance criteria are in [`docs/plans/03-aurea-studio.md`](docs/plans/03-aurea-studio.md) and [`docs/plans/04-roadmap.md`](docs/plans/04-roadmap.md).
