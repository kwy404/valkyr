#!/usr/bin/env bash
# Builds valkyr-macos-<arch>.pkg from a staged install tree.
#
#   packaging/macos/build-pkg.sh dist/stage 1.2.3 arm64 dist/valkyr-macos-arm64.pkg
#
# The package installs into /Applications/Valkyr, or into
# ~/Applications/Valkyr when the user picks "Install for me only" (no
# administrator password). It has no install scripts: no services, no
# launch agents, nothing outside that folder.
#
# Signing: set MACOS_INSTALLER_IDENTITY to a "Developer ID Installer"
# identity in the keychain to sign the product archive. Binaries inside the
# stage should already be signed with codesign (see the release workflow).
set -euo pipefail

stage="$1"
version="${2#v}"
arch="$3"
out="$4"
here="$(cd "$(dirname "$0")" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

pkgbuild \
  --root "$stage" \
  --identifier io.github.kwy404.valkyr \
  --version "$version" \
  --install-location /Applications/Valkyr \
  --ownership recommended \
  "$work/valkyr-component.pkg"

mkdir -p "$work/resources"
cp "$here/../../installer/assets/LICENSE.txt" "$work/resources/LICENSE.txt"
cp "$here/welcome.html" "$work/resources/welcome.html"
if [ -f "$here/../icons/valkyr-256.png" ]; then
  cp "$here/../icons/valkyr-256.png" "$work/resources/background.png"
fi

host_arch="$arch"
[ "$arch" = "x64" ] && host_arch="x86_64"
sed -e "s/@VERSION@/$version/g" -e "s/@ARCH@/$host_arch/g" \
  "$here/distribution.xml" > "$work/distribution.xml"

sign_args=()
if [ -n "${MACOS_INSTALLER_IDENTITY:-}" ]; then
  sign_args=(--sign "$MACOS_INSTALLER_IDENTITY")
else
  echo "warning: MACOS_INSTALLER_IDENTITY not set; the .pkg is unsigned" >&2
fi

productbuild \
  --distribution "$work/distribution.xml" \
  --resources "$work/resources" \
  --package-path "$work" \
  ${sign_args[@]+"${sign_args[@]}"} \
  "$out"
echo "wrote $out"
