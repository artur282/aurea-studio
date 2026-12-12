#!/usr/bin/env bash
# Smoke-tests the packaged macOS DMG: mount, verify signature, run the CLI and
# check the bundled voice. Intended for a macOS CI runner.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

VERSION="$(grep -m1 '^version = ' Cargo.toml | sed -E 's/.*"([^"]+)".*/\1/')"
DMG="$(find dist -maxdepth 1 -name '*.dmg' | head -n1)"
[[ -n "$DMG" ]] || { echo "no DMG in dist/" >&2; exit 2; }
MOUNT="$(mktemp -d)"
cleanup() { hdiutil detach "$MOUNT" >/dev/null 2>&1 || true; rmdir "$MOUNT" >/dev/null 2>&1 || true; }
trap cleanup EXIT

hdiutil attach "$DMG" -nobrowse -readonly -mountpoint "$MOUNT" >/dev/null
APP="$MOUNT/Aurea Studio.app"
[[ -d "$APP" ]] || { echo "Aurea Studio.app missing from $DMG" >&2; exit 2; }
codesign --verify --deep --strict "$APP"

OUTPUT="$("$APP/Contents/MacOS/aurea-studio" --version)"
echo "$OUTPUT"
[[ "$OUTPUT" == *"$VERSION"* ]] || { echo "version mismatch: expected $VERSION, got $OUTPUT" >&2; exit 2; }

VOICE="$APP/Contents/Resources/voices/es_ES-carlfm-x_low/es_ES-carlfm-x_low.onnx"
[[ -f "$VOICE" ]] || { echo "bundled voice missing from the app" >&2; exit 2; }
echo "macOS DMG smoke test passed"
