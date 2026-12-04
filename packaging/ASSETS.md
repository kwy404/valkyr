# Release assets

Every release attaches the files below with the same names, without a
version number, so this URL always serves the newest build:

    https://github.com/kwy404/valkyr/releases/latest/download/<asset>

The website reads the tables in this file. One asset per line, the name in
backticks in the first column.

## Installers (branded setup app)

| Asset | Platform | Notes |
| --- | --- | --- |
| `valkyr-setup-windows-x64.exe` | Windows x64 | Per user, no admin. Downloads the selected components and verifies them. |
| `valkyr-setup-windows-arm64.exe` | Windows arm64 | Same, for Windows on Arm. |
| `valkyr-setup-macos-arm64.zip` | macOS Apple silicon | `Valkyr Setup.app`, zipped. |
| `valkyr-setup-macos-x64.zip` | macOS Intel | `Valkyr Setup.app`, zipped. |
| `valkyr-setup-linux-x64` | Linux x64 | Run `chmod +x` first. Needs an X11 or XWayland session. |
| `valkyr-setup-linux-arm64` | Linux arm64 | Same, for arm64. |

## Native packages

| Asset | Platform | Notes |
| --- | --- | --- |
| `valkyr-windows-x64.msi` | Windows x64 | Per user MSI, installs to `%LOCALAPPDATA%\Programs\valkyr`, adds `bin` to the user PATH. |
| `valkyr-windows-arm64.msi` | Windows arm64 | Same, for Windows on Arm. |
| `valkyr-macos-arm64.pkg` | macOS Apple silicon | Installs to `/Applications/Valkyr` (or `~/Applications/Valkyr` for the current user only). |
| `valkyr-macos-x64.pkg` | macOS Intel | Same. |
| `valkyr-macos-arm64.dmg` | macOS Apple silicon | Drag the `Valkyr` folder to Applications. |
| `valkyr-macos-x64.dmg` | macOS Intel | Same. |
| `valkyr-linux-x64.AppImage` | Linux x64 | Runs the `valkyr` CLI; `server` as first argument runs `valkyr-server`. |
| `valkyr-linux-arm64.AppImage` | Linux arm64 | Same. |
| `valkyr-linux-x64.deb` | Debian, Ubuntu x64 | Includes the systemd unit (not enabled). |
| `valkyr-linux-arm64.deb` | Debian, Ubuntu arm64 | Same. |
| `valkyr-linux-x64.rpm` | Fedora, RHEL, openSUSE x64 | Includes the systemd unit (not enabled). |
| `valkyr-linux-arm64.rpm` | Fedora, RHEL, openSUSE arm64 | Same. |

## Archives

| Asset | Platform | Notes |
| --- | --- | --- |
| `valkyr-x86_64-pc-windows-msvc.zip` | Windows x64 | Portable zip: binaries, `lib/`, `include/`. |
| `valkyr-aarch64-pc-windows-msvc.zip` | Windows arm64 | Portable zip. |
| `valkyr-x86_64-unknown-linux-gnu.tar.gz` | Linux x64 | Tarball. |
| `valkyr-aarch64-unknown-linux-gnu.tar.gz` | Linux arm64 | Tarball. |
| `valkyr-aarch64-apple-darwin.tar.gz` | macOS Apple silicon | Tarball. |
| `valkyr-x86_64-apple-darwin.tar.gz` | macOS Intel | Tarball. |

Each archive holds one top level folder named `valkyr-<version>-<target>`.

## Verification

| Asset | Notes |
| --- | --- |
| `SHA256SUMS` | SHA-256 of every other asset (`sha256sum -c SHA256SUMS --ignore-missing`). |
| `manifest.json` | Installer manifest: version and every payload file with size, SHA-256, target and component. |
| `manifest.json.sig` | ed25519 signature of `manifest.json` (128 hex digits). Absent when the release was built without the signing secret. |

Build provenance attestations for every asset and for the container image
are published with GitHub artifact attestations
(`gh attestation verify <file> --repo kwy404/valkyr`).

## Installer payload files

The setup app downloads single files instead of archives, so an update only
fetches files whose SHA-256 changed. They are named

    payload-<target>-<install path with / replaced by .>

where `<target>` is the Rust target triple, or `any` for files that are the
same everywhere. For example `payload-x86_64-pc-windows-msvc-bin.valkyr-server.exe`,
`payload-aarch64-apple-darwin-lib.libvalkyr_ffi.dylib`, `payload-any-include.valkyr.h`,
`payload-any-LICENSE-MIT`. `manifest.json` lists the exact names; they are
not meant for direct download.

## Container image

    docker pull ghcr.io/kwy404/valkyr-server:latest

Tags: `latest` (newest stable release), `<major>.<minor>` and `<version>`;
platforms `linux/amd64` and `linux/arm64`.
