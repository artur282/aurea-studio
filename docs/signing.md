# Signing and notarization

The release workflow produces **unsigned** installers unless the secrets below exist. The build and smoke tests pass without them; Gatekeeper and SmartScreen show their normal warnings.

## macOS

Requirements:

- Apple Developer Program membership.
- A **Developer ID Application** certificate with its private key, exported as a password-protected `.p12`.
- An app-specific password for the Apple ID used for notarization.

Repository secrets:

| Secret | Value |
|---|---|
| `APPLE_CERTIFICATE_P12` | base64 of the `.p12` (`base64 -i cert.p12 | pbcopy`) |
| `APPLE_CERTIFICATE_PASSWORD` | password of the `.p12` |
| `APPLE_SIGNING_IDENTITY` | e.g. `Developer ID Application: Name (TEAMID)` |
| `APPLE_ID` | Apple ID email |
| `APPLE_TEAM_ID` | 10-character team id |
| `APPLE_APP_PASSWORD` | app-specific password (not the account password) |

The workflow imports the certificate into a temporary keychain, signs the app with hardened runtime, builds the DMG, submits it with `notarytool --wait` and staples the ticket. Verify a downloaded DMG with:

    spctl --assess --type execute --verbose "Aurea Studio.app"
    xcrun stapler validate aurea-studio-vX.Y.Z-aarch64-apple-darwin.dmg

Without the secrets the script uses an ad-hoc signature and skips notarization.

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

Certificate-backed signing cannot run until the secrets exist; the workflow hooks are already in place.