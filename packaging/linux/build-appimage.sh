#!/usr/bin/env bash
# Builds valkyr-linux-<arch>.AppImage from a staged install tree.
#
#   APPIMAGETOOL=./appimagetool packaging/linux/build-appimage.sh dist/stage x64 dist/valkyr-linux-x64.AppImage
#
# The AppImage runs the valkyr command line tool; `server` as the first
# argument runs valkyr-server instead:
#
#   ./valkyr-linux-x64.AppImage init
#   ./valkyr-linux-x64.AppImage server --config valkyr.toml
set -euo pipefail

stage="$1"
arch="$2"
out="$3"
here="$(cd "$(dirname "$0")" && pwd)"
tool="${APPIMAGETOOL:-appimagetool}"
case "$arch" in
  x64) appimage_arch=x86_64 ;;
  arm64) appimage_arch=aarch64 ;;
  *) echo "unknown arch $arch" >&2; exit 1 ;;
esac

app="$(mktemp -d)/valkyr.AppDir"
trap 'rm -rf "$(dirname "$app")"' EXIT
mkdir -p "$app/usr/bin" "$app/usr/lib" "$app/usr/include" "$app/usr/share/doc/valkyr"
install -m755 "$stage/bin/valkyr" "$stage/bin/valkyr-server" "$app/usr/bin/"
cp "$stage"/lib/* "$app/usr/lib/"
cp "$stage/include/valkyr.h" "$app/usr/include/"
for f in README.md LICENSE-MIT LICENSE-APACHE; do
  [ -f "$stage/$f" ] && cp "$stage/$f" "$app/usr/share/doc/valkyr/"
done
cp "$here/../icons/valkyr-256.png" "$app/valkyr.png"
cp "$here/valkyr.desktop" "$app/valkyr.desktop"
cat > "$app/AppRun" <<'RUN'
#!/bin/sh
here="$(dirname "$(readlink -f "$0")")"
if [ "${1:-}" = "server" ]; then
  shift
  exec "$here/usr/bin/valkyr-server" "$@"
fi
exec "$here/usr/bin/valkyr" "$@"
RUN
chmod 755 "$app/AppRun"

ARCH="$appimage_arch" APPIMAGE_EXTRACT_AND_RUN=1 "$tool" --no-appstream "$app" "$out"
echo "wrote $out"
