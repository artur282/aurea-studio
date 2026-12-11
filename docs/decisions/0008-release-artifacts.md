# ADR 0008: Release artifacts

**Status:** accepted, 2026-12-11
**Context:** M8 requires packaging, checksums and a reproducible release path for Linux.

## Decision

- `scripts/package.sh <version>` builds three artifacts from the release binary:
  - `aurea-studio-v<version>-x86_64-unknown-linux-gnu.tar.gz`
  - `aurea-studio_<version>_amd64.deb` with a desktop entry, scalable icon, README and copyright
  - `aurea-studio-<version>-x86_64.AppImage` when `APPIMAGETOOL` points at the official tool
- The Debian package declares FFmpeg and the X11/xkb runtime libraries as dependencies because the desktop shell loads them at runtime.
- `scripts/sbom.py` writes a CycloneDX 1.5 SBOM from `cargo metadata --locked`; the release workflow publishes it next to `SHA256SUMS`.
- The tag workflow builds on Ubuntu 24.04. The resulting binary links the runner glibc, so the documented Ubuntu floor is 24.04 for v1; a static/musl build is future work.
- Piper and voices stay app-managed downloads (ADR 0005). FFmpeg is a system dependency; bundling it is a licensing and size decision left for later.
- There is no auto-update in v1; users upgrade by installing a newer artifact.

## Consequences

- Every tagged release is built once and all artifacts share the same binary.
- AppImage creation needs network access only at release time, never at runtime.
- The AppImage is not a sandbox: it runs with the user's permissions like the tarball and the deb.
