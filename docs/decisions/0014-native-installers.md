# ADR 0014: Native macOS and Windows installers

**Status:** accepted, 2026-12-12
**Context:** v1.3.0 shipped bare macOS tar.gz files and a Windows zip. That proves the binaries work but gives users no application bundle, no installer, no Start Menu entry and no uninstall path.

## Decision

- **macOS:** the release builds `Aurea Studio.app` from the compiled binary, an `Info.plist` (bundle id `io.github.artur282.aureastudio`, minimum macOS 11) and an `.icns` generated from the existing icon. The app is placed in a compressed `.dmg` with an `Applications` symlink.
- **Windows:** the release builds an Inno Setup installer with the executable, Start Menu entry, optional desktop shortcut and uninstaller. The portable zip remains available.
- The installers are **unsigned by default**. macOS gets an ad-hoc signature so the bundle is structurally valid; Gatekeeper still warns. Windows SmartScreen still warns.
- Optional signing is wired through repository secrets:
  - `APPLE_SIGNING_IDENTITY` plus `APPLE_ID`, `APPLE_TEAM_ID` and `APPLE_APP_PASSWORD`: Developer ID signing with hardened runtime, notarization and stapling.
  - `WINDOWS_CERTIFICATE_BASE64` plus `WINDOWS_CERTIFICATE_PASSWORD`: Authenticode signing of the installer.
- A manual `Package check` workflow builds the DMG and installer without publishing. It is the validation path before a release tag; it avoids burning release tags on packaging failures.
- The existing tar.gz and zip artifacts stay, so users who do not want an installer keep the portable form.

## Consequences

- Users get a normal macOS drag-to-Applications experience and a Windows installer with shortcuts and uninstall.
- The binaries are still unsigned until certificates are configured; warnings remain and are documented, never hidden.
- The macOS Intel build is slow on GitHub-hosted runners; the release matrix tolerates the wait.
- No auto-update or background installer is introduced.
