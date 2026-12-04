# Sign and ship your own driver

The valkyr project publishes source code and unsigned CI artifacts only.
It never signs a driver, an app or a system extension for anybody. Each
studio that ships tier 3 builds its own copy with its own identity, signs
it with its own certificates and is the publisher players see. This keeps
one studio's mistake or leaked key away from every other game, and keeps
the project out of the trust chain.

What you need:

| Platform | Item | From |
|---|---|---|
| Windows driver | EV code signing certificate | a CA on Microsoft's list, issued to your company |
| Windows driver | Partner Center hardware program account | Microsoft, registered with the EV certificate |
| Windows companion app | code signing certificate (EV or OV) | any code signing CA |
| macOS system extension | `com.apple.developer.endpoint-security.client` entitlement | Apple, on request for your team |
| macOS companion app | Developer ID Application certificate, notarization | Apple Developer Program |

## 1. Create your driver identity

Copy `crates/valkyr-driver-identity/identity.example.toml` into your own
repository and change every value: service and device name, display name,
company, product, version and an ObRegisterCallbacks altitude that does
not collide with other drivers.

Create the report key pair. The 32 byte seed signs the batches the driver
sends to the agent; the public key is pinned by your agent build.

```sh
head -c 32 /dev/urandom | xxd -p -c 64          # the seed, keep it secret
VALKYR_REPORT_SEED=<seed hex> cargo run -p valkyr-driver-identity -- pubkey
```

Put the printed key in `report_public_key`, store the seed as the
`VALKYR_REPORT_SEED` secret, and check the file:

```sh
VALKYR_REPORT_SEED=<seed hex> cargo run -p valkyr-driver-identity -- check identity.toml --release
```

`--release` refuses the public development key and a seed that does not
match the public key. Remember that the seed ends up inside the driver
binary (see `threat-model.md`); use a new one per game or per major
release if you want to limit the effect of an extraction.

## 2. Keep the EV certificate in an HSM

EV certificates are issued on hardware (a token or a cloud HSM); the
private key cannot be exported. For CI the practical option is a cloud HSM
such as Azure Key Vault Premium, used by `AzureSignTool`. Store these
secrets in your repository or organization:

| Secret | Value |
|---|---|
| `VALKYR_REPORT_SEED` | report seed, 64 hex characters |
| `AZURE_KEY_VAULT_URI` | `https://<vault>.vault.azure.net` |
| `AZURE_CERT_NAME` | certificate name in the vault |
| `AZURE_TENANT_ID`, `AZURE_CLIENT_ID`, `AZURE_CLIENT_SECRET` | service principal with sign permission on the key |

A local USB token works as well: run the same steps by hand with
`signtool sign /fd SHA256 /tr <timestamp url> /td SHA256 /n "<subject>"`.

## 3. Build and sign in CI

Call the reusable workflow from your repository:

```yaml
jobs:
  driver:
    uses: kwy404/valkyr-guard/.github/workflows/driver-sign.yml@main
    with:
      identity: security/valkyr-identity.toml
      valkyr_guard_ref: <tag or commit you reviewed>
    secrets: inherit
```

Pin `valkyr_guard_ref` to a commit you reviewed. The workflow:

1. runs `valkyr-driver-identity check --release` on your identity;
2. builds the driver with your identity and seed;
3. packages `<service>.sys`, `.inf` and `.cat`;
4. signs the `.sys` with your EV certificate, rebuilds the catalog, signs
   the `.cat`;
5. builds `<service>.cab` for attestation with `makecab` and signs it;
6. uploads the result as an artifact.

Each signing step is skipped when its secrets are missing, so the same
workflow gives an unsigned package to try the pipeline first.

## 4. Microsoft attestation signing

Windows 10 and 11 load only drivers signed by Microsoft. For a driver that
installs on client Windows, attestation signing is enough (no HLK tests):

1. In Partner Center, Hardware dashboard, create a new driver submission.
2. Upload the signed `.cab` from step 3.
3. Select attestation signing and the Windows 10 and 11 x64 targets.
4. When the submission finishes, download the package signed by
   Microsoft. Ship that `.sys`, `.inf` and `.cat`, not your own signed
   ones.

Attestation signed drivers do not load when Secure Boot policy requires
WHQL (some enterprise machines and Windows in S mode); the agent then
reports tier 3 as unavailable.

## 5. Test signing before you have certificates

`crates/valkyr-guard-kmdf/package.ps1 -TestSign` signs with a self signed
certificate. Load it only on a test VM with `bcdedit /set testsigning on`
and Secure Boot off; see `kernel-sensor.md` for the full steps. Never ship
a test signed build: players would have to turn off a security feature to
load it, and the kernel sensor reports drivers that load unsigned.

## 6. macOS

1. Request the Endpoint Security entitlement for your team (Apple
   Developer, "Request an entitlement"). Approval can take weeks.
2. Create a provisioning profile for the system extension bundle id that
   includes the entitlement, and a Developer ID Application certificate.
3. Sign the extension and the app with hardened runtime:
   `codesign --force --options runtime --entitlements ext.entitlements --sign "Developer ID Application: <Team>" <bundle>`.
4. Notarize with `xcrun notarytool submit <zip> --wait`, then
   `xcrun stapler staple <app>`.

## 7. Companion app

`.github/workflows/companion.yml` builds the tray app and agent on three
platforms and signs them only when your secrets exist:

| Secret | Use |
|---|---|
| `AZURE_*` (as above, any code signing certificate) | Windows executables via AzureSignTool |
| `APPLE_CERT_P12_BASE64`, `APPLE_CERT_PASSWORD`, `APPLE_SIGNING_IDENTITY` | macOS codesign |
| `APPLE_ID`, `APPLE_TEAM_ID`, `APPLE_APP_PASSWORD` | notarization |

Without them it uploads unsigned builds, which is what the valkyr project
itself publishes.
