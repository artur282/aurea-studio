#!/usr/bin/env bash
# Downloads and verifies the bundled default voice (public domain).
# Usage: scripts/fetch-voice.sh <destination-directory>
set -euo pipefail

DEST="${1:?destination directory required}"
KEY="es_ES-carlfm-x_low"
BASE="https://huggingface.co/rhasspy/piper-voices/resolve/main/es/es_ES/carlfm/x_low"
TARGET="$DEST/$KEY"
mkdir -p "$TARGET"

download() {
  local name="$1" expected_size="$2" expected_md5="$3"
  local path="$TARGET/$name"
  if [[ -f "$path" ]]; then
    local current_size current_md5
    current_size="$(file_size "$path")"
    current_md5="$(md5_of "$path")"
    if [[ "$current_size" == "$expected_size" && "$current_md5" == "$expected_md5" ]]; then
      return
    fi
  fi
  curl --retry 5 --retry-delay 3 --retry-all-errors -fsSL -o "$path" "$BASE/$name"
  local size md5
  size="$(file_size "$path")"
  md5="$(md5_of "$path")"
  if [[ "$size" != "$expected_size" || "$md5" != "$expected_md5" ]]; then
    rm -f "$path"
    echo "checksum mismatch for $name: size=$size md5=$md5" >&2
    exit 2
  fi
}

file_size() {
  if stat -f%z "$1" >/dev/null 2>&1; then stat -f%z "$1"; else stat -c%s "$1"; fi
}

md5_of() {
  if command -v md5sum >/dev/null 2>&1; then md5sum "$1" | cut -d' ' -f1; else md5 -q "$1"; fi
}

download "$KEY.onnx" 28130791 4137b5aee01ea6241080fc4dbe59a8ee
download "$KEY.onnx.json" 4159 f4ab058cc8b5d024f1b123d06049df22
download "MODEL_CARD" 250 19cb47bbe9e07e8d7937cfd39027d3a9

echo "voice ready: $TARGET"
ls -lh "$TARGET"
