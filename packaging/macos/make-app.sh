#!/usr/bin/env bash
# Wraps the installer binary in "Valkyr Setup.app" so it can be opened from
# Finder, then zips it as valkyr-setup-macos-<arch>.zip.
#
#   packaging/macos/make-app.sh target/aarch64-apple-darwin/release/valkyr-installer 1.2.3 arm64 dist
#
# Signing and notarization happen in the release workflow when the Apple
# secrets are present (see packaging/SIGNING.md).
set -euo pipefail

bin="$1"
version="${2#v}"
arch="$3"
outdir="$4"
here="$(cd "$(dirname "$0")" && pwd)"
app="$outdir/Valkyr Setup.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$bin" "$app/Contents/MacOS/valkyr-setup"
chmod 755 "$app/Contents/MacOS/valkyr-setup"

icons="$here/../icons"
if command -v iconutil >/dev/null && [ -f "$icons/valkyr-1024.png" ]; then
  set_dir="$(mktemp -d)/valkyr.iconset"
  mkdir -p "$set_dir"
  for s in 16 32 128 256 512; do
    sips -z "$s" "$s" "$icons/valkyr-1024.png" --out "$set_dir/icon_${s}x${s}.png" >/dev/null
    d=$((s * 2))
    sips -z "$d" "$d" "$icons/valkyr-1024.png" --out "$set_dir/icon_${s}x${s}@2x.png" >/dev/null
  done
  iconutil -c icns "$set_dir" -o "$app/Contents/Resources/valkyr.icns"
fi

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Valkyr Setup</string>
  <key>CFBundleDisplayName</key><string>Valkyr Setup</string>
  <key>CFBundleIdentifier</key><string>io.github.kwy404.valkyr.setup</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleExecutable</key><string>valkyr-setup</string>
  <key>CFBundleIconFile</key><string>valkyr.icns</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

if [ -n "${MACOS_APP_IDENTITY:-}" ]; then
  codesign --force --options runtime --timestamp --sign "$MACOS_APP_IDENTITY" "$app"
fi
(cd "$outdir" && ditto -c -k --keepParent "Valkyr Setup.app" "valkyr-setup-macos-$arch.zip")
echo "wrote $outdir/valkyr-setup-macos-$arch.zip"
