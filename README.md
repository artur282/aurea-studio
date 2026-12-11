# Aurea Studio

Prepara tus audiolibros en el escritorio, con voces locales y sin nube, y pásalos a Áurea.

[![CI](https://github.com/artur282/aurea-studio/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/artur282/aurea-studio/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Status: M1–M3](https://img.shields.io/badge/status-M1%E2%80%93M3%20%C2%B7%20CLI-yellow)](ROADMAP.md)

> **Status: M1–M5 core implemented with real Piper (voices, downloads, USB/LAN export), plus the M7 MCP tool set.** EPUB import, the SQLite library, app-managed Piper and voice downloads, the Piper/FFmpeg pipeline, sentence marks, resumable conversion, a desktop workshop (egui/eframe) and an MCP stdio server work and are covered by tests. Real end-to-end: the app downloaded Piper 1.2.0 and a Spanish voice, converted a book and produced a valid Ogg/Opus plus marks. The GPUI shell was rejected after the G4 probe (ADR 0004). The full settings screen (M5), PDF import (M6), MCP AI helpers and packaging (M8) are **not implemented yet**. There is no release, demo video or published metric.

## Why Aurea Studio

Áurea reads EPUB and PDF on Android. Preparing an audiobook on a phone is slow, and real-time text-to-speech drains the battery. Aurea Studio moves that work to the desktop: import the book, split it into chapters and sentences, synthesize with local Piper voices, encode Ogg/Opus with FFmpeg and export the bundle plus sentence marks to the phone. No cloud, no account, no telemetry.

The first target is Linux with a pure-Rust GPUI interface. The core is built so the CLI and the future UI share the same services.

## What works today

- A Cargo workspace with `crates/ai-core`, `crates/mcp-kit`, `crates/aurea-core`, `crates/aurea-import`, `crates/aurea-store`, `crates/aurea-tts` and `apps/aurea-studio`.
- `aurea-core`: domain model (book, chapter, sentence, voice, job), UUIDv7 ids, RFC 3339 timestamps, job state machine, marks schema with validation, deterministic text normalization and language-aware sentence splitting (protects titles, decimals, URLs, emails and dialogue).
- `aurea-import`: EPUB container, OPF metadata, spine reading order, cover extraction, HTML-to-paragraph extraction, DRM/encryption rejection, SHA-256 content hashes and a configurable size limit. PDF returns a clear “arrives in M6” error.
- `aurea-store`: SQLite (bundled) migrations for the plan schema, books/chapters/sentences, voices, jobs and `job_chapters`, settings, cascade deletes and crash recovery (`running` jobs become `paused`).
- `aurea-tts`: Piper subprocess with `--length_scale = 1 / speed`, FFmpeg Ogg/Opus encoding, real WAV frame durations, sentence marks, atomic output, cancellation and temp cleanup, voice folder inspection and local installation.
- `aurea-pipeline`: one service layer (import, voice installation, conversion with job selection, resume cache, progress, assembly and metadata) shared by the CLI, the desktop UI and MCP.
- `aurea-voices`: public voice catalog (Hugging Face), MD5-verified voice downloads and the app-managed Piper runtime download.
- `aurea-ui`: egui/eframe desktop shell with library, import, convert with live progress and cancel, a voice catalog with in-app downloads, voices and jobs.
- `aurea-mcp`: MCP stdio server with `list_books`, `list_voices`, `job_status` (read) and `convert_book` (`--allow-write`), built on `mcp-kit`.
- CLI: `import`, `library list|show|delete`, `voices list|install`, `convert` (resume, `--force`, `--keep-temp`, `--json`, `--quiet`), `jobs list|status`, `mcp`, plus the Phase 0 provider commands (`providers`, `models`, `chat`, `version`).
- AI core: provider types, async provider trait, registry, JSON config, built-in catalog, secret-store trait and OpenAI-compatible, Anthropic, Gemini and mock adapters.
- `mcp-kit`: tool registry with JSON Schema, read-only default, `--allow-write` guard and a JSON-RPC stdio server.
- 80 tests; no network is required. Real audio tests are gated by `AUREA_AUDIO_TESTS=1`.

## Run it

    git clone https://github.com/artur282/aurea-studio.git
    cd AureaStudio
    cargo test --workspace

    cargo run -q -p aurea-studio -- import ~/Books/book.epub --json
    cargo run -q -p aurea-studio -- library list
    cargo run -q -p aurea-studio -- piper install          # app-managed Piper runtime
    cargo run -q -p aurea-studio -- voices catalog --language es
    cargo run -q -p aurea-studio -- voices download es_ES-carlfm-x_low
    cargo run -q -p aurea-studio -- convert <book-id> --voice es_ES-carlfm-x_low
    cargo run -q -p aurea-studio -- export <book-id> --to /media/usb --zip
    cargo run -q -p aurea-studio -- export <book-id> --serve   # one-time LAN link + QR
    cargo run -q -p aurea-studio -- jobs status <job-id>
    cargo run -q -p aurea-studio -- mcp --allow-write   # MCP over stdio
    cargo run -q -p aurea-studio -- ui                  # desktop shell (or no subcommand)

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

Áurea currently writes per-chapter camelCase sidecars. Emitting those directly from Aurea Studio is an interop task for M5; the plan schema is authoritative for this repository.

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
                                   ├── conversion service (aurea-pipeline)
                                   ├── EPUB import (aurea-import)
                                   ├── Piper TTS (aurea-tts)
                                   ├── FFmpeg encode (aurea-tts)
                                   └── optional AI helpers (ai-core)

Rules: `aurea-core` has no UI and no I/O beyond the filesystem types it stores; `aurea-import`, `aurea-tts` and `aurea-store` implement the pipeline around it; `apps/aurea-studio` dispatches subcommands and will host GPUI in M4. The CLI and the future UI call the same services.

## Repository layout

    AureaStudio/
      crates/ai-core/         AI provider registry, adapters, config, secret-store trait
      crates/mcp-kit/         MCP tool registry and stdio JSON-RPC server
      crates/aurea-core/      Domain model, text processing, marks, job state machine
      crates/aurea-import/    EPUB import
      crates/aurea-store/     SQLite library and job persistence
      crates/aurea-tts/       Piper synthesis, FFmpeg encoding, voice packages
      crates/aurea-pipeline/  Shared services (import, voices, conversion, resume, metadata)
      crates/aurea-mcp/       MCP stdio server and tool registry
      crates/aurea-ui/        egui/eframe desktop shell
      apps/aurea-studio/      CLI entry point (future desktop entry point)
      docs/plans/             Complete product and platform plan
      docs/decisions/         Architecture decision records
      .github/                CI, release, Dependabot and issue/PR templates
      ROADMAP.md              Now / Next / Later
      Makefile                fmt, clippy, test, build

## Requirements

- Rust stable (the toolchain file pins the stable channel)
- GNU Make
- A graphical session for the desktop shell (X11 or Wayland)
- FFmpeg with `libopus` for conversion

Piper and the voices are downloaded by the app (`aurea-studio piper install`, `voices download`). Network access happens only for those explicit commands or the matching UI buttons. Real audio tests run only with `AUREA_AUDIO_TESTS=1`; network catalog tests with `AUREA_NETWORK_TESTS=1`.

## Development

    make fmt
    make check       # fmt-check, clippy with -D warnings, tests
    make build       # release binary for aurea-studio

See [`CONTRIBUTING.md`](CONTRIBUTING.md) for the issue-first workflow and commit conventions.

## CI and releases

- Every push and pull request to `main` runs rustfmt, clippy with `-D warnings`, the workspace tests, a release build and a workflow YAML parse.
- Releases are tag-driven (`v*`). The workflow builds a Linux tarball, writes `SHA256SUMS` and publishes a GitHub release. There is no release yet.

## Security and privacy

- Local-first: no account, no telemetry and no cloud TTS.
- AI keys, when enabled, live in the OS keyring; they are never logged or written to the repository.
- The future LAN export server will bind to the local network, use a one-time token with a short expiry, reject path traversal and never expose the library root directly.
- Book text is untrusted input: prompts will treat it as data, not instructions.
- Report a vulnerability through [GitHub private advisory](https://github.com/artur282/aurea-studio/security/advisories/new), never in a public issue.

## Limitations

- The desktop UI is a thin egui/eframe shell (`aurea-studio ui`): library, import, convert with progress, voices and jobs. GPUI was rejected after the G4 probe; see ADR 0004. The shell has no automated UI test and its visual QA is manual.
- MCP `convert_book` blocks the stdio server while it runs (local, single-user v1).
- Real Piper synthesis is verified: Piper 1.2.0 and `es_ES-carlfm-x_low` were downloaded by the app and produced a 9.8 s Ogg/Opus book with sentence marks. The UI click-through is still manual.
- PDF import, LAN/USB export, MCP tools, AI helpers and packaging are specified, not built.
- The marks schema follows the plan; direct Áurea camelCase sidecars and LAN/USB export are pending in M5.
- Only Linux Piper assets are mapped (x86_64, aarch64, armv7l); macOS/Windows downloads are not wired yet.
- The provider catalog is a starting point, not a live model registry.

## License

MIT. See [`LICENSE`](LICENSE).