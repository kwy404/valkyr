#!/usr/bin/env bash
# Builds valkyr-linux-<arch>.deb from a staged install tree with dpkg-deb.
#
#   packaging/linux/build-deb.sh dist/stage 1.2.3 x64 dist/valkyr-linux-x64.deb
#
# Layout: /usr/bin/valkyr, /usr/bin/valkyr-server, /usr/lib/valkyr/
# (FFI libraries), /usr/include/valkyr.h, and the systemd unit in
# /usr/lib/systemd/system. The service is installed but NOT enabled or
# started: the package has no maintainer scripts.
set -euo pipefail

stage="$1"
version="${2#v}"
arch="$3"
out="$4"
here="$(cd "$(dirname "$0")" && pwd)"
case "$arch" in
  x64) debarch=amd64 ;;
  arm64) debarch=arm64 ;;
  *) echo "unknown arch $arch" >&2; exit 1 ;;
esac
# Debian versions use ~ for pre releases: 1.2.3-rc.1 sorts before 1.2.3.
debversion="${version/-/\~}"

root="$(mktemp -d)"
trap 'rm -rf "$root"' EXIT
install -Dm755 "$stage/bin/valkyr" "$root/usr/bin/valkyr"
install -Dm755 "$stage/bin/valkyr-server" "$root/usr/bin/valkyr-server"
install -Dm644 "$stage/lib/libvalkyr_ffi.so" "$root/usr/lib/valkyr/libvalkyr_ffi.so"
install -Dm644 "$stage/lib/libvalkyr_ffi.a" "$root/usr/lib/valkyr/libvalkyr_ffi.a"
install -Dm644 "$stage/include/valkyr.h" "$root/usr/include/valkyr.h"
install -Dm644 "$here/../systemd/valkyr-server.service" "$root/usr/lib/systemd/system/valkyr-server.service"
install -Dm644 "$here/valkyr.desktop" "$root/usr/share/applications/valkyr.desktop"
for s in 16 24 32 48 64 128 256 512; do
  install -Dm644 "$here/../icons/valkyr-$s.png" "$root/usr/share/icons/hicolor/${s}x${s}/apps/valkyr.png"
done
install -d "$root/usr/share/doc/valkyr"
for f in README.md LICENSE-MIT LICENSE-APACHE; do
  [ -f "$stage/$f" ] && install -m644 "$stage/$f" "$root/usr/share/doc/valkyr/$f"
done
cat > "$root/usr/share/doc/valkyr/copyright" <<COPY
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: valkyr
Source: https://github.com/kwy404/valkyr

Files: *
Copyright: the valkyr contributors
License: MIT or Apache-2.0
COPY

size_kb="$(du -sk "$root/usr" | cut -f1)"
mkdir -p "$root/DEBIAN"
cat > "$root/DEBIAN/control" <<CONTROL
Package: valkyr
Version: $debversion
Architecture: $debarch
Maintainer: Alexandre Kohler <thekaway404@gmail.com>
Installed-Size: $size_kb
Depends: libc6 (>= 2.31), libgcc-s1
Section: net
Priority: optional
Homepage: https://kwy404.github.io/valkyr/
Description: open anti-cheat server, CLI and client SDK
 valkyr is an open, server authoritative anti-cheat. No kernel driver,
 no spying. This package ships valkyr-server (HTTP API, trust ledger,
 review jury, signed webhooks), the valkyr command line tool, the C FFI
 library and header, and a hardened systemd unit (not enabled).
CONTROL

dpkg-deb --root-owner-group -Zxz --build "$root" "$out"
echo "wrote $out"
