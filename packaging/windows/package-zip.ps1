# Builds the portable Windows zip: valkyr-<target>.zip holding a folder
# valkyr-<version>-<target> with the binaries at the top, lib/, include/
# and the license files (the layout every release so far used).
#
#   pwsh packaging/windows/package-zip.ps1 -Target x86_64-pc-windows-msvc `
#        -BinDir target/x86_64-pc-windows-msvc/release -Version 1.2.3
#
# For a local check against a debug build:
#
#   pwsh packaging/windows/package-zip.ps1 -BinDir target/debug -Version 0.0.0-dev

param(
    [string]$Target = "x86_64-pc-windows-msvc",
    [Parameter(Mandatory = $true)][string]$BinDir,
    [Parameter(Mandatory = $true)][string]$Version,
    [string]$OutDir = "dist"
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$Version = $Version -replace '^v', ''
$name = "valkyr-$Version-$Target"
$stage = Join-Path $OutDir $name
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force (Join-Path $stage 'lib'), (Join-Path $stage 'include') | Out-Null

Copy-Item (Join-Path $BinDir 'valkyr-server.exe'), (Join-Path $BinDir 'valkyr.exe') $stage
Copy-Item (Join-Path $BinDir 'valkyr_ffi.dll'), (Join-Path $BinDir 'valkyr_ffi.dll.lib'), (Join-Path $BinDir 'valkyr_ffi.lib') (Join-Path $stage 'lib')
Copy-Item (Join-Path $root 'crates/valkyr-ffi/include/valkyr.h') (Join-Path $stage 'include')
foreach ($doc in 'README.md', 'LICENSE-MIT', 'LICENSE-APACHE') {
    $p = Join-Path $root $doc
    if (Test-Path $p) { Copy-Item $p $stage } else { Write-Warning "$doc not found, not packaged" }
}

$zip = Join-Path $OutDir "valkyr-$Target.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
Compress-Archive -Path $stage -DestinationPath $zip
Write-Host "wrote $zip"
Get-ChildItem -Recurse $stage | Select-Object -ExpandProperty FullName
