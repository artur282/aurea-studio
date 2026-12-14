# 0019 — Desktop application icon

- Status: accepted
- Date: 2026-12-14

## Context

Aurea Studio and the Android app Áurea share the same product identity. The
desktop package still carried an older placeholder icon while the Android app
already had the final open-book-and-music-mark artwork.

## Decision

The canonical desktop source is `packaging/icon-source.png`, the 512 px
transparent Áurea artwork. `scripts/make-icon.py` composes it on the Papel
ink-brown rounded square and generates:

- `packaging/aurea-studio.png` (1024 px) for macOS and AppImage;
- `packaging/aurea-studio-512.png` and `-256.png` for the Linux hicolor theme;
- `packaging/aurea-studio.ico` (16–256 px) for Windows and Inno Setup;
- `crates/aurea-ui/assets/icon-256.rgba` for the eframe viewport icon.

The runtime sets the icon both in the viewport builder and with a one-shot
`ViewportCommand::Icon` so X11 window managers receive `_NET_WM_ICON`. Linux
desktop entries and the AppImage use the generated PNG; macOS builds the ICNS
from the 1024 px PNG; the Windows installer embeds the ICO and uses it for the
setup, shortcuts and uninstaller.

## Consequences

- One source asset drives every platform and installer.
- Regenerate with `python3 scripts/make-icon.py` after changing the artwork.
- The previous hand-drawn SVG placeholder was removed; Linux uses the PNG
  sizes above.
- The icon is original artwork from the Áurea project, maintained by the same
  author.
