# ADR 0015: Bundle the default Spanish Piper voice

**Status:** accepted, 2026-12-12
**Context:** A fresh install still needed a network download before the first conversion. The app catalog works, but the first-run experience should be offline and deterministic.

## Decision

- Bundle **es_ES-carlfm-x_low**: public-domain dataset, 28,130,791-byte ONNX, 4,159-byte config, 16 kHz, compatible with the managed Piper 1.2.0. The model card is included.
- Packaging downloads the voice at build time and verifies both the byte size and MD5 from the public catalog (ADR 0005). A mismatch fails the build; the voice is never committed to Git.
- Install locations:
  - Linux deb/AppImage: `/usr/share/aurea-studio/voices`.
  - macOS: `Aurea Studio.app/Contents/Resources/voices`.
  - Windows and portable tarball: `voices` beside the executable.
- On startup, the CLI (and therefore the UI and MCP) looks for that read-only directory, copies every missing voice into `~/AureaStudio/voices` and registers it in SQLite. Existing voices are never overwritten; repeated starts are no-ops.
- The voice catalog and in-app downloads stay available for every other voice.

## Consequences

- First-run conversion works offline with a usable Spanish voice.
- Installers grow by about 28 MB; the portable tarball and zip include the voice too.
- The bundled voice is a default, not a lock-in: users can install and select any catalog voice.
- Updating the bundled voice requires changing the pinned URL, size and MD5 in `scripts/fetch-voice.sh`/`.ps1` and the ADR.
