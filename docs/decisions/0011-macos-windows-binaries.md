# ADR 0011: macOS and Windows binaries

**Status:** accepted, 2026-12-11
**Context:** v1 was Linux-only. The Rust workspace, egui shell and Piper runtime are portable, and the public GitHub release already produces Linux artifacts.

## Decision

- The release workflow builds unsigned desktop binaries on GitHub-hosted runners:
  - `x86_64-apple-darwin` on `macos-15-intel`
  - `aarch64-apple-darwin` on `macos-15`
  - `x86_64-pc-windows-msvc` on `windows-2022`
- macOS ships a tar.gz containing the `aurea-studio` executable; Windows ships a zip containing `aurea-studio.exe`. There is no `.app`, `.dmg`, `.msi` or installer yet.
- CI runs `cargo check --workspace --locked` on those three runners on every push, so portability regressions fail before a tag.
- The OS keyring uses the native backend per target: `linux-native` (kernel keyutils), `apple-native` (Keychain) and `windows-native` (Credential Manager).
- The managed Piper runtime maps the official macOS x64, macOS arm64 and Windows amd64 archives. Windows archives are extracted as zip; macOS uses the tar.gz archive. The managed binary is `piper` or `piper.exe`.
- Opening a folder uses `xdg-open`, `open` or `cmd /C start` per target.
- FFmpeg, Poppler and Tesseract remain system dependencies on every platform. The macOS/Windows release binaries are not bundled with them.
- The binaries are unsigned. macOS Gatekeeper and Windows SmartScreen will warn until signing is added; the README documents how to run them.

## Consequences

- Users can run the CLI, MCP server and desktop shell on macOS and Windows with the same bundle contract.
- There is no native installer, code signing, notarization or auto-update yet. Packaging polish is a separate step.
- CI has three extra check jobs and the release has three extra build jobs; a failing platform blocks the release instead of silently publishing an untested artifact.
- The Linux release keeps the deb, AppImage, tarball, SBOM and checksums. The cross-platform jobs add only tar.gz/zip binaries.
