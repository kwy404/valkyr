#!/usr/bin/env bash
# Builds a styled drag to Applications disk image from a staged install tree.
#
#   packaging/macos/build-dmg.sh dist/stage 1.2.3 dist/valkyr-macos-arm64.dmg
#
# Layout: the "Valkyr" folder on the left, an Applications link on the
# right, background art from dmg-background.png (drawn as
# dmg-background.svg). Window styling uses Finder through AppleScript; on a
# headless runner without Finder access the image is still produced, just
# without the custom layout.
set -euo pipefail

stage="$1"
version="${2#v}"
out="$3"
here="$(cd "$(dirname "$0")" && pwd)"
vol="valkyr $version"
work="$(mktemp -d)"
trap 'hdiutil detach "/Volumes/$vol" -quiet 2>/dev/null || true; rm -rf "$work"' EXIT

# hdiutil sometimes fails with "Resource busy" (exit 16) on hosted runners
# while Spotlight or diskarbitrationd still holds the image. Retry a few times.
retry() {
  local n
  for n in 1 2 3 4 5; do
    if "$@"; then
      return 0
    fi
    echo "warning: $1 failed (attempt $n), retrying" >&2
    sleep $((n * 3))
  done
  "$@"
}

src="$work/src"
mkdir -p "$src/.background"
cp -R "$stage" "$src/Valkyr"
ln -s /Applications "$src/Applications"
cp "$here/dmg-background.png" "$src/.background/background.png"
if [ -f "$here/dmg-background@2x.png" ]; then
  cp "$here/dmg-background@2x.png" "$src/.background/background@2x.png"
fi

# Volume icon: the valkyr mark on the mounted disk and on the .dmg itself.
icons="$here/../icons"
if command -v iconutil >/dev/null && [ -f "$icons/valkyr-1024.png" ]; then
  set_dir="$work/valkyr.iconset"
  mkdir -p "$set_dir"
  for s in 16 32 128 256 512; do
    sips -z "$s" "$s" "$icons/valkyr-1024.png" --out "$set_dir/icon_${s}x${s}.png" >/dev/null
    d=$((s * 2))
    sips -z "$d" "$d" "$icons/valkyr-1024.png" --out "$set_dir/icon_${s}x${s}@2x.png" >/dev/null
  done
  iconutil -c icns "$set_dir" -o "$src/.VolumeIcon.icns"
fi

rw="$work/rw.dmg"
retry hdiutil create -quiet -srcfolder "$src" -volname "$vol" -fs HFS+ -format UDRW -size 200m "$rw"
retry hdiutil attach -quiet -readwrite -noverify -noautoopen "$rw"
if [ -f "$src/.VolumeIcon.icns" ] && command -v SetFile >/dev/null; then
  SetFile -a C "/Volumes/$vol" || echo "warning: could not mark the volume icon" >&2
fi

if ! osascript <<APPLESCRIPT
tell application "Finder"
  tell disk "$vol"
    open
    set current view of container window to icon view
    set toolbar visible of container window to false
    set statusbar visible of container window to false
    set the bounds of container window to {200, 120, 860, 520}
    set opts to the icon view options of container window
    set arrangement of opts to not arranged
    set icon size of opts to 96
    set text size of opts to 13
    set background picture of opts to file ".background:background.png"
    set position of item "Valkyr" of container window to {170, 210}
    set position of item "Applications" of container window to {490, 210}
    update without registering applications
    delay 1
    close
  end tell
end tell
APPLESCRIPT
then
  echo "warning: Finder styling failed; the image keeps the default layout" >&2
fi

sync
retry hdiutil detach -quiet "/Volumes/$vol" || hdiutil detach -force -quiet "/Volumes/$vol"
rm -f "$out"
retry hdiutil convert -quiet "$rw" -format UDZO -imagekey zlib-level=9 -o "$out"
if [ -n "${MACOS_APP_IDENTITY:-}" ]; then
  codesign --force --timestamp --sign "$MACOS_APP_IDENTITY" "$out"
fi
echo "wrote $out"
