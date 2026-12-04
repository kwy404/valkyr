# Builds the per user MSI with WiX v4 from a staged install tree (see
# packaging/make-manifest.py stage). WiX is installed by the release
# workflow; locally: dotnet tool install --global wix --version 4.0.5 and
# wix extension add -g WixToolset.UI.wixext/4.0.5
#
#   pwsh packaging/windows/build-msi.ps1 -Stage dist/stage -Version 1.2.3 -Arch x64 -Out dist/valkyr-windows-x64.msi

param(
    [Parameter(Mandatory = $true)][string]$Stage,
    [Parameter(Mandatory = $true)][string]$Version,
    [ValidateSet('x64', 'arm64')][string]$Arch = 'x64',
    [Parameter(Mandatory = $true)][string]$Out
)

$ErrorActionPreference = 'Stop'
# MSI versions are numeric: 1.2.3-rc.1 becomes 1.2.3.
$msiVersion = ($Version -replace '^v', '') -replace '[-+].*$', ''
$here = $PSScriptRoot
$stageFull = (Resolve-Path $Stage).Path
$icon = Join-Path $here '..\icons\valkyr.ico'
foreach ($doc in 'README.md', 'LICENSE-MIT', 'LICENSE-APACHE') {
    if (-not (Test-Path (Join-Path $stageFull $doc))) {
        # The MSI lists these files; keep the build working without them.
        Set-Content -Path (Join-Path $stageFull $doc) -Value "See https://github.com/kwy404/valkyr" -Encoding utf8
    }
}
wix build (Join-Path $here 'valkyr.wxs') `
    -arch $Arch `
    -ext WixToolset.UI.wixext `
    -d "Version=$msiVersion" `
    -d "SourceDir=$stageFull" `
    -d "IconFile=$icon" `
    -d "LicenseRtf=$(Join-Path $here 'license.rtf')" `
    -d "BannerBmp=$(Join-Path $here 'banner.bmp')" `
    -d "DialogBmp=$(Join-Path $here 'dialog.bmp')" `
    -o $Out
if ($LASTEXITCODE -ne 0) { throw "wix build failed" }
Write-Host "wrote $Out"
