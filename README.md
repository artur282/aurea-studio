# Aurea Studio

Prepara tus audiolibros en el escritorio, con voces locales y sin nube, y pásalos a Áurea.

[![Biblioteca de Aurea Studio](docs/demo/library.png)](docs/demo/demo.mp4)

[![CI](https://github.com/artur282/aurea-studio/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/artur282/aurea-studio/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Status: M1–M8](https://img.shields.io/badge/status-M1%E2%80%93M8%20%C2%B7%20v1.16.0-brightgreen)](ROADMAP.md)

> **Status: M1–M8 complete on Linux, macOS and Windows (v1.16.0), with post-v1 OCR (including mixed PDFs), batch conversion, verified self-update from GitHub releases, waveform previews, the Pressing Room desktop design with three additional interface styles and selectable color palettes, real book covers, native file/folder pickers, voice previews and language filters, automated visual snapshots, the chapter editor, multi-voice casting, pronunciation dictionary, chapter restructuring, background audio ducking, M4B/MP3 export and a desktop UI localized into the 10 most spoken languages.** EPUB and text-PDF import, scanned-PDF OCR (optional Poppler + Tesseract), the SQLite library, app-managed Piper and voice downloads, the Piper/FFmpeg pipeline, sentence marks, resumable conversion, batch conversion, an update check and self-update, a peak waveform preview, a desktop workshop (egui/eframe) with settings and export, an MCP stdio server and Debian/AppImage/tarball packaging all work and are covered by tests. Real end-to-end: the app downloaded Piper 1.2.0 and a Spanish voice, imported EPUB, text-PDF and scanned-PDF books, converted them and produced valid Ogg/Opus files plus per-sentence marks. GPUI was rejected after the G4 probe (ADR 0004). The CI also builds unsigned macOS (Intel and Apple Silicon) and Windows binaries with native keyrings and app-managed Piper (ADR 0011).

## Why Aurea Studio

Áurea reads EPUB and PDF on Android. Preparing an audiobook on a phone is slow, and real-time text-to-speech drains the battery. Aurea Studio moves that work to the desktop: import the book, split it into chapters and sentences, synthesize with local Piper voices, encode Ogg/Opus with FFmpeg and export the bundle plus sentence marks to the phone. No cloud, no account, no telemetry.

The target is Linux with an egui/eframe desktop shell. The CLI, the UI and the MCP server share the same pipeline services.

## What works today

- A Cargo workspace with `crates/ai-core`, `crates/mcp-kit`, `crates/aurea-core`, `crates/aurea-import`, `crates/aurea-store`, `crates/aurea-tts`, `crates/aurea-pipeline`, `crates/aurea-voices`, `crates/aurea-mcp`, `crates/aurea-ui` and `apps/aurea-studio`.
- `aurea-core`: domain model (book, chapter, sentence, voice, job), UUIDv7 ids, RFC 3339 timestamps, job state machine, marks schema with validation, deterministic text normalization and language-aware sentence splitting (protects titles, decimals, URLs, emails and dialogue).
- `aurea-import`: EPUB container, OPF metadata, spine reading order, cover extraction, HTML-to-paragraph extraction, DRM/encryption rejection, SHA-256 content hashes and a configurable size limit. PDF imports the text layer page by page (page fallback chapters, Info metadata, encrypted files rejected) and uses Poppler + Tesseract OCR for pages with no text layer, including image-only pages of mixed PDFs (ADR 0009, ADR 0025).
- `aurea-store`: SQLite (bundled) migrations for the plan schema, books/chapters/sentences, voices, jobs and `job_chapters`, settings, chapter/sentence/dialogue voice overrides (ADR 0020), per-book pronunciations (ADR 0022), chapter reorder/merge/split and diff data (ADR 0023), cascade deletes, crash recovery (`running` jobs become `paused`) and non-destructive text/title overrides with restore.
- `aurea-tts`: Piper subprocess with `--length_scale = 1 / speed`, per-sentence voice dispatch and WAV resampling, FFmpeg Ogg/Opus encoding, background mixing with sidechain ducking (ADR 0024), real WAV frame durations, sentence marks, atomic output, cancellation and temp cleanup, voice folder inspection, local installation/removal and discovery of installer-bundled voices.
- `aurea-pipeline`: one service layer (import, voice installation, conversion with job selection, multi-voice casting and pronunciation rewrites, resume cache, incremental chapter cache, progress, assembly, background mixing, metadata, bundle/M4B/MP3 export and an optional peak waveform cache) shared by the CLI, the desktop UI and MCP.
- `aurea-voices`: public voice catalog (Hugging Face), MD5-verified voice downloads and the app-managed Piper runtime download.
- `aurea-ui`: egui/eframe desktop shell with the Pressing Room design (ADR 0026/0027, superseding the Papel desktop tokens of ADR 0016/0018), real book covers with procedural jackets as fallback, inline conversion progress in the Press run panel, a proofing-desk chapter editor, the shared Áurea app icon (ADR 0019) and egui_kittest image snapshots (issue #37): library with native file picker and folder scan, EPUB/PDF import with drag-and-drop, chapter/sentence editor with persistent overrides and incremental re-render, voice casting controls, pronunciation pane, chapter reorder/merge/split and diff view (ADR 0020, ADR 0022, ADR 0023), convert/re-render with live progress, a sequential press queue with Pause/Resume/Retry and removable entries, installed voices with confirmed removal, background audio settings, a voice catalog with language filters, audio preview, in-app downloads and Installed markers, a press log with queue and job controls, conditional bundle/M4B/MP3 export and a settings screen (appearance first with System/Light/Dark themes, four interface styles and five color palettes, folders with native pickers, defaults, keep-temp, background audio, interface language and verified self-update) persisted in SQLite. Interface styles (Pressing Room, Reading Room, Tape Deck and Blueprint) and color palettes (Press ink, Botanical, Harbor, Lamplight and Mono ink, each with light and dark variants) preview live from Settings > Appearance (ADR 0030). The interface is localized into English, Spanish, Simplified Chinese, Hindi, French, Arabic, Bengali, Russian, Portuguese and Urdu with automatic system-locale detection, a language selector in Settings > Appearance, and bundled OFL Noto fallback fonts for every script (ADR 0029).
- `aurea-mcp`: MCP stdio server with `list_books`, `list_voices`, `job_status` (read), `convert_book` and `export_to_device` (`--allow-write`), built on `mcp-kit`.
- CLI: `ui`, `import` (EPUB/PDF, `--ocr-language`, `--no-ocr`), `library list|show|delete`, `voices list|install|catalog|download|remove`, `piper install|status`, `cast show|dialogue|chapter|sentence`, `pronounce list|set|remove`, `chapters show|move|merge|split`, `convert` (resume, `--force`, `--keep-temp`, `--background`, `--background-volume`, `--json`, `--quiet`), `batch` (language filter, parent output folder, skip existing bundles, background flags), `waveform` (peak preview, cached), `export` (folder/zip/LAN, `--format bundle|m4b|mp3`, `--android-sidecars` adds per-chapter audio and camelCase sidecars), `jobs list|status|remove`, `update check|install`, `mcp`, plus `providers list|test|set-key|delete-key`, `models`, `chat` and `version`.
- AI core: provider types, async provider trait, registry, JSON config, built-in catalog, OS-keyring secret store (kernel keyutils on Linux) with an environment fallback, and OpenAI-compatible, Anthropic, Gemini and mock adapters. AI is optional; conversion never calls a model.
- `mcp-kit`: tool registry with JSON Schema, read-only default, `--allow-write` guard and a JSON-RPC stdio server.
- Packaging: `scripts/package.sh` builds the tarball, a `.deb` with desktop entry, the Áurea icon set and AppStream metadata, an AppImage when `APPIMAGETOOL` is available, and a CycloneDX SBOM. The tag workflow publishes all artifacts with `SHA256SUMS` (ADR 0008).
- 182 tests (including egui_kittest visual snapshots); no network is required. Real audio tests are gated by `AUREA_AUDIO_TESTS=1`; network catalog tests by `AUREA_NETWORK_TESTS=1`; OCR tests by `AUREA_OCR_TESTS=1`.

## Run it

    git clone https://github.com/artur282/aurea-studio.git
    cd AureaStudio
    cargo test --workspace
    UPDATE_SNAPSHOTS=true cargo test -p aurea-ui --lib renders_   # refresh visual baselines after a UI change

    cargo run -q -p aurea-studio -- import ~/Books/book.epub --json
    cargo run -q -p aurea-studio -- import ~/Books/text-book.pdf --json
    cargo run -q -p aurea-studio -- library list
    cargo run -q -p aurea-studio -- piper install          # app-managed Piper runtime
    cargo run -q -p aurea-studio -- voices catalog --language es
    cargo run -q -p aurea-studio -- voices download es_ES-carlfm-x_low
    cargo run -q -p aurea-studio -- convert <book-id> --voice es_ES-carlfm-x_low
    cargo run -q -p aurea-studio -- batch --voice es_ES-carlfm-x_low --out /media/usb
    cargo run -q -p aurea-studio -- waveform <book-id>
    cargo run -q -p aurea-studio -- update check
    cargo run -q -p aurea-studio -- update install   # download, verify SHA256SUMS and replace
    cargo run -q -p aurea-studio -- export <book-id> --to /media/usb --zip
    cargo run -q -p aurea-studio -- export <book-id> --serve   # one-time LAN link + QR
    cargo run -q -p aurea-studio -- jobs status <job-id>
    cargo run -q -p aurea-studio -- mcp --allow-write   # MCP over stdio
    cargo run -q -p aurea-studio -- ui                  # desktop workshop (or no subcommand)
    printf '%s' "$OPENAI_API_KEY" | cargo run -q -p aurea-studio -- providers set-key openai

La interfaz sigue el locale del sistema (`LANG`/`LC_ALL`/`LC_MESSAGES`) y se puede cambiar en **Ajustes > Apariencia**. Idiomas: English, Español, 中文, हिन्दी, Français, العربية, বাংলা, Русский, Português y اردو.

The data root is `~/AureaStudio` (override with `--data-dir` or `AUREA_STUDIO_HOME`):

    ~/AureaStudio/
      library.db
      bin/piper/piper          # app-managed Piper runtime
      library/<book-id>/source.epub
      library/<book-id>/cover.jpg
      voices/catalog.json
      voices/<voice-id>/voice.onnx
      voices/<voice-id>/voice.onnx.json
      output/<book-slug>/book.opus
      output/<book-slug>/book.marks.json
      output/<book-slug>/cover.jpg
      output/<book-slug>/metadata.json
      temp/<job-id>/                  # resumable chapter cache

`convert` resumes a paused or crashed job: completed chapters are reused from the temp cache, never re-encoded. A finished bundle is not overwritten without `--force`.

## Install

Download the artifacts from the [latest release](https://github.com/artur282/aurea-studio/releases).

**Linux**

    # Debian/Ubuntu
    sudo apt install ./aurea-studio_1.16.0_amd64.deb

    # AppImage (no installation)
    chmod +x aurea-studio-1.16.0-x86_64.AppImage
    ./aurea-studio-1.16.0-x86_64.AppImage

    # Portable tarball
    tar -xzf aurea-studio-v1.16.0-x86_64-unknown-linux-gnu.tar.gz

**macOS** (unsigned; Intel and Apple Silicon)

    # Recommended: DMG, drag Aurea Studio.app to Applications
    open aurea-studio-v1.16.0-aarch64-apple-darwin.dmg      # Apple Silicon
    open aurea-studio-v1.16.0-x86_64-apple-darwin.dmg       # Intel

    # The first launch needs right-click > Open because the app is unsigned.
    # Portable alternative:
    tar -xzf aurea-studio-v1.16.0-x86_64-apple-darwin.tar.gz
    ./aurea-studio ui

**Windows** (unsigned)

    # Installer: Start Menu entry, optional desktop shortcut and uninstaller
    .\aurea-studio-1.16.0-x86_64-pc-windows-msvc-setup.exe

    # Portable alternative
    Expand-Archive aurea-studio-v1.16.0-x86_64-pc-windows-msvc.zip
    .\aurea-studio.exe ui

FFmpeg is a system dependency on every platform. The installers bundle **es_ES-carlfm-x_low** (public domain, 16 kHz), which is installed into the workspace on first start so the first conversion works offline. Piper and every other voice are downloaded from inside the app (Voices tab, or `piper install` / `voices download`). The Linux artifacts are built on Ubuntu 24.04; the macOS and Windows binaries are built on GitHub runners. Settings > Updates (or `update check` / `update install`) checks GitHub releases and downloads, verifies against `SHA256SUMS` and installs the matching portable binary, AppImage or macOS app bundle; package-managed installs whose binary is not writable point to the release page instead. Windows test signing is documented in [`docs/signing.md`](docs/signing.md); macOS builds stay unsigned by decision (Developer ID/notarization is not planned).

## Marks

`book.marks.json` follows the product plan (§3.5): book-level metadata and per-chapter, per-sentence spans measured from the synthesized WAV frames.

    {
      "version": 1,
      "book_id": "…",
      "title": "…",
      "language": "es",
      "voice": "es_ES-sharvard-medium",
      "duration_ms": 123456,
      "chapters": [
        {
          "index": 0,
          "title": "Capítulo 1",
          "start_ms": 0,
          "end_ms": 60000,
          "sentences": [{"start_ms": 0, "end_ms": 2500, "text": "…"}]
        }
      ]
    }

Áurea v1.5.5 imports this bundle directly. Aurea Studio emits the per-chapter camelCase sidecars and audio it consumes: `export --android-sidecars` writes `android/chapter_XXXXX.json` and `android/audio/chapter_XXXXX.opus` (ADR 0013). The book-level marks schema remains the primary contract for this repository.

## Product plan

The complete working plan lives in [`docs/plans/`](docs/plans/):

- [`03-aurea-studio.md`](docs/plans/03-aurea-studio.md) — import, text normalization, Piper, FFmpeg, marks, library, export, GPUI, SQLite, CLI, MCP, AI, security, testing and milestones.
- [`00-shared-platform.md`](docs/plans/00-shared-platform.md) — conventions, provider registry, MCP, CLI, security, testing and documentation standards.
- [`04-roadmap.md`](docs/plans/04-roadmap.md) — phase order, dependencies, pre-flight cut and decision gates.
- [`portfolio-2027.md`](docs/plans/portfolio-2027.md) — the three-product portfolio and the market evidence.
- [`IMPLEMENTATION-NOTE.md`](docs/plans/IMPLEMENTATION-NOTE.md) — how the Rust core is organized in this repository.

## Architecture

    Desktop UI (egui) ────┐
    CLI (clap) ───────────┼── core services ── SQLite
    MCP (stdio) ──────────┘        │
                                   ├── conversion pipeline (aurea-pipeline)
                                   ├── EPUB/PDF import (aurea-import)
                                   ├── Piper TTS (aurea-tts)
                                   ├── FFmpeg encode (aurea-tts)
                                   ├── voice/Piper downloads (aurea-voices)
                                   └── optional AI helpers (ai-core)

Rules: `aurea-core` has no UI and no I/O beyond the filesystem types it stores; `aurea-import`, `aurea-tts`, `aurea-store` and `aurea-voices` implement the pipeline around it; `apps/aurea-studio` dispatches subcommands. The CLI, the desktop UI and MCP call the same services.

## Repository layout

    AureaStudio/
      crates/ai-core/         AI provider registry, adapters, config, secret-store trait
      crates/mcp-kit/         MCP tool registry and stdio JSON-RPC server
      crates/aurea-core/      Domain model, text processing, marks, job state machine
      crates/aurea-import/    EPUB and text PDF import
      crates/aurea-store/     SQLite library and job persistence
      crates/aurea-tts/       Piper synthesis, FFmpeg encoding, voice packages
      crates/aurea-pipeline/  Shared services (import, voices, conversion, resume, metadata)
      crates/aurea-mcp/       MCP stdio server and tool registry
      crates/aurea-ui/        egui/eframe desktop shell
      apps/aurea-studio/      CLI and desktop entry point
      packaging/              Desktop entry, icons and AppStream metadata
      scripts/                Release packaging and SBOM
      docs/plans/             Complete product and platform plan
      docs/decisions/         Architecture decision records
      docs/demo/              Demo script and screenshots
      .github/                CI, release, Dependabot and issue/PR templates
      ROADMAP.md              Now / Next / Later
      Makefile                fmt, clippy, test, build

## Requirements

- Rust stable (the toolchain file pins the stable channel)
- GNU Make
- A graphical session for the desktop shell: X11 or Wayland on Linux, macOS 15+, or Windows 10+
- FFmpeg with `libopus` for conversion; set `AUREA_FFMPEG` to use a static build
- Poppler (`pdftoppm`) and Tesseract with the desired language data only for scanned PDFs; without them text-layer PDFs still work
- macOS: `brew install ffmpeg poppler tesseract`; Windows: install FFmpeg with `winget` or Chocolatey, and Tesseract/Poppler only for scans

The installers include the bundled public-domain voice. Piper and any additional voice are downloaded by the app (`aurea-studio piper install`, `voices download`). The managed runtime supports Linux x86_64/aarch64/armv7l, macOS x86_64/aarch64 and Windows x86_64. Independent chapters are synthesized in parallel: `AUREA_PIPER_JOBS=1..8` controls the worker count (default `min(4, CPU cores)`). Network access happens only for those explicit commands or the matching UI buttons. Real audio tests run only with `AUREA_AUDIO_TESTS=1`; network catalog tests with `AUREA_NETWORK_TESTS=1`; OCR tests with `AUREA_OCR_TESTS=1`.

## Development

    make fmt
    make check       # fmt-check, clippy with -D warnings, tests
    make build       # release binary for aurea-studio

See [`CONTRIBUTING.md`](CONTRIBUTING.md) for the issue-first workflow and commit conventions.

## CI and releases

- Every push and pull request to `main` runs rustfmt, clippy with `-D warnings`, the workspace tests, a release build and a workflow YAML parse.
- Releases are tag-driven (`v*`). The workflow builds the Linux tarball, the `.deb`, the AppImage and a CycloneDX SBOM, writes `SHA256SUMS` and publishes a GitHub release (ADR 0008).

## Security and privacy

- Local-first: no account, no telemetry and no cloud TTS.
- AI keys, when enabled, live in the OS keyring; they are never logged or written to the repository.
- The LAN export server binds to the local address, uses a one-time token with a short expiry, answers only the download path and never exposes the library root (ADR 0006).
- Book text is untrusted input: any AI prompt treats it as data, not instructions.
- Report a vulnerability through [GitHub private advisory](https://github.com/artur282/aurea-studio/security/advisories/new), never in a public issue.

## Limitations

- The desktop UI is a thin egui/eframe shell (`aurea-studio ui`): library with file/folder pickers and real covers, import, chapter/sentence editor with casting, pronunciation, chapter restructuring and diff view, convert with a sequential press queue and Pause/Resume/Retry, voices with language filters/preview/removal, jobs with queue and log controls, export (bundle/M4B/MP3) and settings with updates. The incremental chapter cache lives under the data root's `temp/chapter-cache`; it is keyed by chapter id and derived data, safe to delete and can grow to roughly the per-chapter audio size. GPUI was rejected after the G4 probe; see ADR 0004. The shell is covered by `egui_kittest` image snapshots under `crates/aurea-ui/tests/snapshots` (run with `cargo test -p aurea-ui --lib`; refresh with `UPDATE_SNAPSHOTS=true`); interactive QA still uses `computer-use-linux`.
- MCP `convert_book` blocks the stdio server while it runs (local, single-user v1).
- Real Piper synthesis and PDF conversion are verified end to end with Piper 1.2.0 and `es_ES-carlfm-x_low`.
- OCR requires Poppler and Tesseract on `PATH`; a PDF with no text layer fails with exit code 5 and an install hint when they are missing. Mixed PDFs OCR only their image-only pages and keep text pages untouched. Long OCR imports are synchronous and have no progress bar.
- The desktop export writes Áurea camelCase sidecars and per-chapter audio with `--android-sidecars`, including chapter-relative times and UTF-16 offsets (ADR 0013). Áurea v1.5.5 imports the resulting zip as a ready book, verified on the AVD.
- The macOS DMG stays unsigned by decision (Developer ID/notarization is not planned), so Gatekeeper warns; the Windows installer is signed with a self-signed test certificate, so SmartScreen still warns. See [`docs/signing.md`](docs/signing.md). Self-update is explicit and verified with `SHA256SUMS`; it replaces the portable binary, AppImage path or macOS app bundle, while package-managed installs (.deb/system package) rely on their package manager when the binary is not writable.
- FFmpeg is not bundled; a static build can be selected with `AUREA_FFMPEG` (ADR 0012).
- The provider catalog is a starting point, not a live model registry. AI keys use the native keyring: kernel keyutils, macOS Keychain or Windows Credential Manager.

## License

MIT. See [`LICENSE`](LICENSE).