# Aurea Studio

Prepara tus audiolibros en el escritorio, con voces locales y sin nube, y pásalos a Áurea.

[![CI](https://github.com/artur282/aurea-studio/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/artur282/aurea-studio/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Status: Phase 0](https://img.shields.io/badge/status-phase%200%20%C2%B7%20Rust%20core-yellow)](ROADMAP.md)

> **Status: Phase 0.** This repository contains the Rust shared core and the complete plan. The GPUI desktop app, EPUB/PDF import, Piper/FFmpeg pipeline and library are **not implemented yet**. There is no packaged release, demo video or published metric.

## Why Aurea Studio

Áurea reads EPUB and PDF on Android. Preparing an audiobook on a phone is slow, and real-time text-to-speech drains the battery. Aurea Studio moves that work to the desktop: import the book, split it into chapters and sentences, synthesize with local Piper voices, encode Ogg/Opus with FFmpeg and export the bundle plus sentence marks to the phone over the LAN or USB. No cloud, no account, no telemetry.

The first target is Linux with a pure-Rust GPUI interface. The core is built so the CLI and the future UI share the same services.

## What works today

- A Cargo workspace with `crates/ai-core`, `crates/mcp-kit` and `apps/aurea-studio`.
- `ai-core`: provider types, async provider trait, registry, JSON config, built-in catalog, secret-store trait and OpenAI-compatible, Anthropic, Gemini and mock adapters.
- `mcp-kit`: tool registry with JSON Schema, read-only default, `--allow-write` guard and a JSON-RPC stdio server (initialize, tools/list, tools/call, ping).
- `aurea-studio` CLI: `providers list`, `providers test`, `models`, `chat` and `version`.
- 15 tests; no live provider call is required.

Run it:

    git clone https://github.com/artur282/aurea-studio.git
    cd AureaStudio
    cargo test --workspace
    cargo run -q -p aurea-studio -- models
    cargo run -q -p aurea-studio -- chat "hola" --provider mock
    cargo run -q -p aurea-studio -- providers list

The mock provider is the default; no API key or network is needed.

## Product plan

The complete working plan lives in [`docs/plans/`](docs/plans/):

- [`03-aurea-studio.md`](docs/plans/03-aurea-studio.md) — import, text normalization, Piper, FFmpeg, marks, library, export, GPUI, SQLite, CLI, MCP, AI, security, testing and milestones.
- [`00-shared-platform.md`](docs/plans/00-shared-platform.md) — conventions, provider registry, MCP, CLI, security, testing and documentation standards.
- [`04-roadmap.md`](docs/plans/04-roadmap.md) — phase order, dependencies, pre-flight cut and decision gates.
- [`portfolio-2027.md`](docs/plans/portfolio-2027.md) — the three-product portfolio and the market evidence.
- [`IMPLEMENTATION-NOTE.md`](docs/plans/IMPLEMENTATION-NOTE.md) — how the Rust core is organized in this repository.

## Planned architecture

    GPUI desktop (Rust) ──┐
    CLI (clap) ───────────┼── core services ── SQLite
    MCP (stdio) ──────────┘        │
                                   ├── EPUB/PDF import
                                   ├── Piper TTS
                                   ├── FFmpeg encode
                                   └── optional AI helpers

The planned crates are `aurea-core` (domain), `aurea-import`, `aurea-tts`, `aurea-store`, `aurea-ai`, `aurea-mcp`, `aurea-cli` and `aurea-ui`. Phase 0 already provides `ai-core` and `mcp-kit`; the next milestone adds the domain and SQLite.

## Repository layout

    AureaStudio/
      crates/ai-core/         Provider registry, adapters, config, secret-store trait
      crates/mcp-kit/         MCP tool registry and stdio JSON-RPC server
      apps/aurea-studio/      CLI entry point (future desktop entry point)
      docs/plans/             Complete product and platform plan
      docs/decisions/         Architecture decision records
      .github/                CI, release, Dependabot and issue/PR templates
      ROADMAP.md              Now / Next / Later
      Makefile                fmt, clippy, test, build

## Requirements

For the current Phase 0:

- Rust stable (the toolchain file pins the stable channel)
- GNU Make

The product phases will add Piper, FFmpeg, GPUI dependencies and packaging tools. Real audio tests will be gated behind `AUREA_AUDIO_TESTS=1`.

## Development

    make fmt
    make check       # fmt-check, clippy with -D warnings, tests
    make build       # release binary for aurea-studio

See [`CONTRIBUTING.md`](CONTRIBUTING.md) for the issue-first workflow and commit conventions.

## CI and releases

- Every push and pull request to `main` runs rustfmt, clippy with `-D warnings`, the workspace tests, a release build and a workflow YAML parse.
- Releases are tag-driven (`v*`). The workflow builds a Linux tarball, writes `SHA256SUMS` and publishes a GitHub release. There is no release yet.
- Branch protection blocks force pushes and deletion; it does not force pull requests for this personal repository.

## Security and privacy

- Local-first: no account, no telemetry and no cloud TTS by default.
- AI keys, when enabled, will live in the OS keyring; they are never logged or written to the repository.
- The future LAN export server will bind to the local network, use a one-time token with a short expiry, reject path traversal and never expose the library root directly.
- Book text is untrusted input: prompts will treat it as data, not instructions.
- Report a vulnerability through [GitHub private advisory](https://github.com/artur282/aurea-studio/security/advisories/new), never in a public issue.

## Limitations

- This is Phase 0: no desktop UI, EPUB/PDF import, Piper, FFmpeg, SQLite library, export, packaging or release.
- The provider catalog is a starting point, not a live model registry. Unknown models are configurable.
- The GPUI version is not integrated yet; the plan documents the stability risk and the fallback decision.
- The CLI currently exposes the platform core, not the audiobook workflow. That arrives in M1–M3.

## License

MIT. See [`LICENSE`](LICENSE).