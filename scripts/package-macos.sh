#!/usr/bin/env bash
# Builds an unsigned (or optionally signed/notarized) macOS .app and .dmg.
#
# Usage: scripts/package-macos.sh <version> [<target>]
# Optional environment:
#   AUREA_BIN                 binary override (default target/release/aurea-studio)
#   APPLE_SIGNING_IDENTITY    Developer ID Application identity
#   APPLE_ID, APPLE_TEAM_ID, APPLE_APP_PASSWORD  notarization credentials
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

VERSION="${1:-}"
TARGET="${2:-$(rustc -vV | sed -n 's/^host: //p')}"
if [[ -z "$VERSION" ]]; then
  VERSION="$(grep -m1 '^version = ' Cargo.toml | sed -E 's/.*"([^"]+)".*/\1/')"
fi
VERSION="${VERSION#v}"
BIN="${AUREA_BIN:-$ROOT/target/release/aurea-studio}"
[[ -x "$BIN" ]] || { echo "build first: $BIN is missing" >&2; exit 2; }

DIST="$ROOT/dist"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$DIST"

APP="$WORK/Aurea Studio.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
install -m755 "$BIN" "$APP/Contents/MacOS/aurea-studio"

ICONSET="$WORK/AureaStudio.iconset"
mkdir -p "$ICONSET"
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" packaging/aurea-studio.png --out "$ICONSET/icon_${size}x${size}.png" >/dev/null
  double=$((size * 2))
  sips -z "$double" "$double" packaging/aurea-studio.png --out "$ICONSET/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/AureaStudio.icns"

sed "s/__VERSION__/$VERSION/g" packaging/macos/Info.plist > "$APP/Contents/Info.plist"

echo "==> bundled voice"
VOICES="$WORK/bundled-voices"
"$ROOT/scripts/fetch-voice.sh" "$VOICES"
cp -R "$VOICES" "$APP/Contents/Resources/voices"

if [[ -n "${APPLE_SIGNING_IDENTITY:-}" ]]; then
  echo "==> signing with Developer ID"
  codesign --force --deep --options runtime --timestamp --sign "$APPLE_SIGNING_IDENTITY" "$APP"
else
  echo "==> ad-hoc signing (unsigned distribution)"
  codesign --force --deep --sign - "$APP"
fi

DMG_STAGE="$WORK/dmg"
mkdir -p "$DMG_STAGE"
cp -R "$APP" "$DMG_STAGE/"
ln -s /Applications "$DMG_STAGE/Applications"
DMG="$DIST/aurea-studio-v${VERSION}-${TARGET}.dmg"
DMG_VOLUME="Aurea Studio $VERSION $TARGET"
for attempt in 1 2 3; do
  if hdiutil create -volname "$DMG_VOLUME" -srcfolder "$DMG_STAGE" -fs HFS+ -ov -format UDZO "$DMG" >/dev/null; then
    break
  fi
  hdiutil detach "/Volumes/$DMG_VOLUME" 2>/dev/null || true
  rm -f "$DMG"
  echo "hdiutil busy; retrying ($attempt/3)" >&2
  sleep 5
done
[[ -f "$DMG" ]] || { echo "hdiutil could not create $DMG" >&2; exit 2; }

if [[ -n "${APPLE_SIGNING_IDENTITY:-}" && -n "${APPLE_ID:-}" && -n "${APPLE_TEAM_ID:-}" && -n "${APPLE_APP_PASSWORD:-}" ]]; then
  echo "==> notarizing"
  xcrun notarytool submit "$DMG" --apple-id "$APPLE_ID" --team-id "$APPLE_TEAM_ID" --password "$APPLE_APP_PASSWORD" --wait
  xcrun stapler staple "$DMG"
fi

echo "==> $DMG"
ls -lh "$DMG"
