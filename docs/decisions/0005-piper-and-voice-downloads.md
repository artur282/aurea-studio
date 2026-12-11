# ADR 0005: app-managed Piper runtime and downloadable voices

**Status:** accepted, 2026-12-11
**Context:** the product must work without manual tool installation. Voices and the Piper runtime are now downloaded from the application (CLI and desktop shell), not copied by hand.

## Sources

- **Voices:** the public `rhasspy/piper-voices` index on Hugging Face (`voices.json` plus `resolve/main/<path>` files). Every file declares size and MD5; both are verified before publishing.
- **Piper runtime:** the official GitHub release `rhasspy/piper` `2023.11.14-2` (`piper_linux_<arch>.tar.gz`). The archive has no published checksum, so it is verified by extracting it and running `piper --version`.

## Layout and behavior

- Catalog cache: `~/AureaStudio/voices/catalog.json`; `voices catalog` refreshes on demand.
- Voices: `~/AureaStudio/voices/<id>/` with `voice.onnx` and `voice.onnx.json`.
- Piper: `~/AureaStudio/bin/piper/piper`, with its bundled libraries and espeak data.
- Downloads happen in a staging directory and are renamed into place; a failed voice download leaves nothing behind.
- Network access only happens on an explicit `piper install`, `voices catalog` or `voices download` (or the equivalent UI button). There is no telemetry and no background polling.
- FFmpeg stays a system dependency: it is much larger, has codec licensing implications, and a clear `missing dependency` error already exists.

## Consequences

- `resolve_piper` prefers the managed binary and falls back to `PATH`, so development machines with a system piper still work.
- The pipeline, CLI, UI and MCP all benefit: `PipelinePaths` gained `bin_dir`.
- Real end-to-end verification is now possible and passed: Piper 1.2.0 and `es_ES-carlfm-x_low` downloaded by the app produced an Ogg/Opus book and valid sentence marks.
- macOS/Windows assets exist in the same release; the arch mapping currently covers Linux x86_64, aarch64 and armv7l.