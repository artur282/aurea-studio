#!/usr/bin/env bash
# Builds the release artifacts: tarball, Debian package, AppImage (when
# APPIMAGETOOL is provided) and a CycloneDX SBOM.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

VERSION="${1:-}"
if [[ -z "$VERSION" ]]; then
  VERSION="$(grep -m1 '^version = ' Cargo.toml | sed -E 's/.*"([^"]+)".*/\1/')"
fi
VERSION="${VERSION#v}"

ARCH="$(uname -m)"
case "$ARCH" in
  x86_64|amd64) DEB_ARCH=amd64; APPIMAGE_ARCH=x86_64 ;;
  aarch64|arm64) DEB_ARCH=arm64; APPIMAGE_ARCH=aarch64 ;;
  *) echo "unsupported architecture: $ARCH" >&2; exit 2 ;;
esac

BIN="$ROOT/target/release/aurea-studio"
[[ -x "$BIN" ]] || { echo "build first: cargo build --release -p aurea-studio" >&2; exit 2; }
command -v dpkg-deb >/dev/null || { echo "dpkg-deb is required for the .deb package" >&2; exit 2; }

DIST="$ROOT/dist"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$DIST"

STRIPPED="$WORK/aurea-studio"
install -m755 "$BIN" "$STRIPPED"
strip --strip-all "$STRIPPED" 2>/dev/null || true

echo "==> bundled voice"
VOICES="$WORK/voices"
"$ROOT/scripts/fetch-voice.sh" "$VOICES"

echo "==> tarball"
tar -C "$WORK" -czf "$DIST/aurea-studio-v$VERSION-$APPIMAGE_ARCH-unknown-linux-gnu.tar.gz" aurea-studio voices

echo "==> deb"
DEB="$WORK/deb"
install -Dm755 "$STRIPPED" "$DEB/usr/bin/aurea-studio"
install -Dm644 "$ROOT/packaging/io.github.artur282.aureastudio.desktop" "$DEB/usr/share/applications/io.github.artur282.aureastudio.desktop"
install -Dm644 "$ROOT/packaging/aurea-studio-256.png" "$DEB/usr/share/icons/hicolor/256x256/apps/aurea-studio.png"
install -Dm644 "$ROOT/packaging/aurea-studio-512.png" "$DEB/usr/share/icons/hicolor/512x512/apps/aurea-studio.png"
install -Dm644 "$ROOT/packaging/aurea-studio.png" "$DEB/usr/share/icons/hicolor/1024x1024/apps/aurea-studio.png"
install -Dm644 "$ROOT/packaging/io.github.artur282.aureastudio.appdata.xml" "$DEB/usr/share/metainfo/io.github.artur282.aureastudio.appdata.xml"
install -Dm644 "$ROOT/README.md" "$DEB/usr/share/doc/aurea-studio/README.md"
install -Dm644 "$ROOT/LICENSE" "$DEB/usr/share/doc/aurea-studio/copyright"
install -d "$DEB/usr/share/aurea-studio"
cp -R "$VOICES" "$DEB/usr/share/aurea-studio/voices"
mkdir -p "$DEB/DEBIAN"
cat > "$DEB/DEBIAN/control" <<CONTROL
Package: aurea-studio
Version: $VERSION
Section: sound
Priority: optional
Architecture: $DEB_ARCH
Maintainer: Aurea Studio contributors <artur282@users.noreply.github.com>
Depends: ffmpeg, libc6, libxkbcommon0, libxkbcommon-x11-0, libx11-6, libxi6, libxcursor1, libxrandr2, libxinerama1
Description: Local audiobook preparation with Piper and FFmpeg
 Import EPUB and text PDF books, synthesize with local Piper voices,
 encode Ogg/Opus with sentence marks, and export the bundle to a phone.
 No cloud, account or telemetry.
CONTROL
dpkg-deb --build --root-owner-group "$DEB" "$DIST/aurea-studio_${VERSION}_${DEB_ARCH}.deb" >/dev/null

echo "==> AppDir"
APPDIR="$WORK/AppDir"
install -Dm755 "$STRIPPED" "$APPDIR/usr/bin/aurea-studio"
install -Dm644 "$ROOT/packaging/io.github.artur282.aureastudio.desktop" "$APPDIR/io.github.artur282.aureastudio.desktop"
install -Dm644 "$ROOT/packaging/io.github.artur282.aureastudio.desktop" "$APPDIR/usr/share/applications/io.github.artur282.aureastudio.desktop"
install -Dm644 "$ROOT/packaging/aurea-studio-256.png" "$APPDIR/usr/share/icons/hicolor/256x256/apps/aurea-studio.png"
install -Dm644 "$ROOT/packaging/aurea-studio-512.png" "$APPDIR/usr/share/icons/hicolor/512x512/apps/aurea-studio.png"
install -Dm644 "$ROOT/packaging/aurea-studio.png" "$APPDIR/aurea-studio.png"
install -Dm644 "$ROOT/packaging/aurea-studio.png" "$APPDIR/.DirIcon"
mkdir -p "$APPDIR/usr/share/metainfo"
install -Dm644 "$ROOT/packaging/io.github.artur282.aureastudio.appdata.xml" "$APPDIR/usr/share/metainfo/io.github.artur282.aureastudio.appdata.xml"
install -d "$APPDIR/usr/share/aurea-studio"
cp -R "$VOICES" "$APPDIR/usr/share/aurea-studio/voices"
cat > "$APPDIR/AppRun" <<'APPRUN'
#!/usr/bin/env bash
exec "${APPDIR}/usr/bin/aurea-studio" "$@"
APPRUN
chmod +x "$APPDIR/AppRun"
if [[ -n "${APPIMAGETOOL:-}" ]]; then
  echo "==> AppImage"
  ARCH="$APPIMAGE_ARCH" VERSION="$VERSION" "$APPIMAGETOOL" --appimage-extract-and-run "$APPDIR" "$DIST/aurea-studio-${VERSION}-${APPIMAGE_ARCH}.AppImage" >/dev/null
else
  echo "APPIMAGETOOL not set; skipping the AppImage (AppDir built in $APPDIR)"
fi

echo "==> SBOM"
python3 "$ROOT/scripts/sbom.py" "$VERSION" "$DIST/aurea-studio-${VERSION}-sbom.cdx.json"

echo "==> checksums"
(cd "$DIST" && sha256sum aurea-studio* > SHA256SUMS)

ls -lh "$DIST"
