#!/usr/bin/env bash
# Builds valkyr-linux-<arch>.rpm from a staged install tree with rpmbuild
# (on Ubuntu: sudo apt-get install rpm).
#
#   packaging/linux/build-rpm.sh dist/stage 1.2.3 x64 dist/valkyr-linux-x64.rpm
#
# Same layout as the .deb. The systemd unit is installed, never enabled.
set -euo pipefail

stage="$(cd "$1" && pwd)"
version="${2#v}"
arch="$3"
out="$4"
here="$(cd "$(dirname "$0")" && pwd)"
case "$arch" in
  x64) rpmarch=x86_64 ;;
  arm64) rpmarch=aarch64 ;;
  *) echo "unknown arch $arch" >&2; exit 1 ;;
esac
# RPM versions cannot hold '-': 1.2.3-rc.1 becomes 1.2.3~rc.1.
rpmversion="${version//-/\~}"

top="$(mktemp -d)"
trap 'rm -rf "$top"' EXIT
mkdir -p "$top"/{BUILD,RPMS,SOURCES,SPECS,SRPMS}
cp "$here/../systemd/valkyr-server.service" "$top/SOURCES/"
cp "$here/valkyr.desktop" "$top/SOURCES/"
icons="$(cd "$here/../icons" && pwd)"

cat > "$top/SPECS/valkyr.spec" <<SPEC
%global debug_package %{nil}
%global __strip /bin/true
Name:           valkyr
Version:        $rpmversion
Release:        1
Summary:        Open anti-cheat server, CLI and client SDK
License:        MIT OR Apache-2.0
URL:            https://kwy404.github.io/valkyr/
BuildArch:      $rpmarch

%description
valkyr is an open, server authoritative anti-cheat. No kernel driver, no
spying. This package ships valkyr-server, the valkyr command line tool, the
C FFI library and header, and a hardened systemd unit (not enabled).

%install
install -Dm755 $stage/bin/valkyr %{buildroot}/usr/bin/valkyr
install -Dm755 $stage/bin/valkyr-server %{buildroot}/usr/bin/valkyr-server
install -Dm644 $stage/lib/libvalkyr_ffi.so %{buildroot}/usr/lib/valkyr/libvalkyr_ffi.so
install -Dm644 $stage/lib/libvalkyr_ffi.a %{buildroot}/usr/lib/valkyr/libvalkyr_ffi.a
install -Dm644 $stage/include/valkyr.h %{buildroot}/usr/include/valkyr.h
install -Dm644 %{_sourcedir}/valkyr-server.service %{buildroot}/usr/lib/systemd/system/valkyr-server.service
install -Dm644 %{_sourcedir}/valkyr.desktop %{buildroot}/usr/share/applications/valkyr.desktop
for s in 16 24 32 48 64 128 256 512; do
  install -Dm644 $icons/valkyr-\$s.png %{buildroot}/usr/share/icons/hicolor/\${s}x\${s}/apps/valkyr.png
done
mkdir -p %{buildroot}/usr/share/doc/valkyr
for f in README.md LICENSE-MIT LICENSE-APACHE; do
  if [ -f $stage/\$f ]; then install -m644 $stage/\$f %{buildroot}/usr/share/doc/valkyr/\$f; fi
done

%files
/usr/bin/valkyr
/usr/bin/valkyr-server
/usr/lib/valkyr
/usr/include/valkyr.h
/usr/lib/systemd/system/valkyr-server.service
/usr/share/doc/valkyr
/usr/share/applications/valkyr.desktop
/usr/share/icons/hicolor/*/apps/valkyr.png
SPEC

rpmbuild --define "_topdir $top" --target "$rpmarch" -bb "$top/SPECS/valkyr.spec"
cp "$top"/RPMS/"$rpmarch"/valkyr-*.rpm "$out"
echo "wrote $out"
