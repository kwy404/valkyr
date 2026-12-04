# Packages the built kernel sensor into a driver folder:
#   <service_name>.sys  <service_name>.inf  <service_name>.cat
#
# Run from crates/valkyr-guard-kmdf after `cargo build --release`, inside a
# WDK environment (Inf2Cat and signtool on PATH).
#
#   ./package.ps1 -Identity path\to\identity.toml -Out ..\..\target\driver
#   ./package.ps1 ... -TestSign            # sign with a local test certificate
#
# Release signing (EV certificate, Microsoft attestation) is not done here;
# see docs/sign-and-ship.md and .github/workflows/driver-sign.yml.

param(
    [string]$Identity = "..\valkyr-driver-identity\identity.example.toml",
    [string]$Out = "..\..\target\driver",
    [string]$BuildProfile = "release",
    [switch]$TestSign
)

$ErrorActionPreference = "Stop"
$root = Resolve-Path "..\.."
$Identity = Resolve-Path $Identity

New-Item -ItemType Directory -Force -Path $Out | Out-Null
$Out = Resolve-Path $Out

# Render the INF for this studio identity.
Push-Location $root
try {
    $service = (cargo run -q -p valkyr-driver-identity -- render $Identity $Out).Trim()
    if ($LASTEXITCODE -ne 0) { throw "identity render failed" }
} finally {
    Pop-Location
}

$dll = Join-Path "target\$BuildProfile" "valkyr_guard_kmdf.dll"
if (-not (Test-Path $dll)) { throw "build the driver first: cargo build --profile $BuildProfile" }
Copy-Item $dll (Join-Path $Out "$service.sys") -Force
Remove-Item (Join-Path $Out "version.rc"), (Join-Path $Out "service_name.txt") -ErrorAction SilentlyContinue

# Catalog over the .sys and .inf.
Inf2Cat.exe /driver:$Out /os:10_X64 /uselocaltime
if ($LASTEXITCODE -ne 0) { throw "Inf2Cat failed" }

if ($TestSign) {
    # Self signed test certificate in the current user's store. Machines
    # that load this build need `bcdedit /set testsigning on` and the
    # certificate in their Trusted Root and Trusted Publishers stores.
    $subject = "CN=valkyr guard test signing"
    $cert = Get-ChildItem Cert:\CurrentUser\My | Where-Object { $_.Subject -eq $subject } | Select-Object -First 1
    if (-not $cert) {
        $cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject $subject -CertStoreLocation Cert:\CurrentUser\My -NotAfter (Get-Date).AddYears(2)
    }
    Export-Certificate -Cert $cert -FilePath (Join-Path $Out "valkyr-guard-test.cer") | Out-Null
    foreach ($f in @("$service.sys", "$service.cat")) {
        signtool.exe sign /fd SHA256 /sha1 $cert.Thumbprint /s My /t http://timestamp.digicert.com (Join-Path $Out $f)
        if ($LASTEXITCODE -ne 0) {
            # No network (or no timestamp server): sign without a timestamp.
            signtool.exe sign /fd SHA256 /sha1 $cert.Thumbprint /s My (Join-Path $Out $f)
            if ($LASTEXITCODE -ne 0) { throw "signtool failed for $f" }
        }
    }
}

Write-Host "driver package: $Out ($service)"
