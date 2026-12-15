# Signing

The release workflow produces **unsigned** macOS artifacts and Windows installers signed with the repository's self-signed test certificate (or unsigned when no Windows secrets exist). The build and smoke tests pass either way; Gatekeeper and SmartScreen show their normal warnings.

## macOS

macOS Developer ID signing and notarization are **not planned**. The packaging script keeps the ad-hoc signature it already uses, and the DMG stays unsigned so users open it with right-click > Open on first launch.

No Apple Developer Program membership, Developer ID certificate or notarization secrets are required. Do not add Apple signing secrets to the repository.

## Windows

Requirements:

- An Authenticode code-signing certificate exported as a password-protected `.pfx`, or access to a cloud signing service.

Repository secrets:

| Secret | Value |
|---|---|
| `WINDOWS_CERTIFICATE_BASE64` | base64 of the `.pfx` |
| `WINDOWS_CERTIFICATE_PASSWORD` | password of the `.pfx` |

The workflow writes the certificate to `RUNNER_TEMP`, finds `signtool.exe` in the Windows SDK, signs the Inno Setup installer with SHA-256 and a DigiCert timestamp. Verify on Windows with:

    Get-AuthenticodeSignature .\aurea-studio-X.Y.Z-x86_64-pc-windows-msvc-setup.exe

Without the secrets the installer remains unsigned.

## What is covered by CI

`Package check` builds the DMGs and installer without publishing and smoke-tests them:

- macOS: mount the DMG, `codesign --verify --deep --strict`, run `--version` from the app bundle and check the bundled voice.
- Windows: silent install, run `--version`, check the bundled voice, then silent uninstall.

## Current repository status (2026-12-14)

- The Windows secrets contain a **self-signed test certificate** (`CN=Aurea Studio Test Signing`, SHA-256 `C2:22:EB:9A:E1:A9:9C:F6:82:57:99:0C:A5:35:26:2C:AF:13:AB:34:6E:A0:12:6E:96:F2:38:32:5D:23:29:01`). `signtool` signs the installer, but `Get-AuthenticodeSignature` reports `UnknownError` because the root is not trusted. SmartScreen still warns.
- The credentials are stored outside the repository under `~/.config/opencode/secrets/aurea-windows-signing/` with mode 600; never commit or share them.
- To replace the test certificate with a CA-issued one, update the same two secrets; no workflow change is needed.
- macOS DMGs stay unsigned by decision; no Developer ID or notarization work is planned.
