# Signing

Three independent kinds of signing protect a valkyr release. The release
workflow (`.github/workflows/release.yml`) runs each one only when its
secrets exist and prints a warning when they are missing, so a fork or a
first release still builds.

| What | Protects | Secrets and variables |
| --- | --- | --- |
| Installer manifest (ed25519) | Every file the setup app installs, repairs or updates | `VALKYR_SIGNING_KEY` secret, `VALKYR_RELEASE_PUBKEY` variable |
| Windows Authenticode | `.exe`, `.dll`, `.msi` (SmartScreen, publisher name) | `WINDOWS_CERT_PFX`, `WINDOWS_CERT_PASSWORD` |
| Apple codesign and notarization | Binaries, `.pkg`, `.dmg`, `Valkyr Setup.app` (Gatekeeper) | `MACOS_CERT_P12`, `MACOS_CERT_PASSWORD`, `MACOS_APP_IDENTITY`, `MACOS_INSTALLER_IDENTITY`, `APPLE_API_KEY_P8`, `APPLE_API_KEY_ID`, `APPLE_API_ISSUER_ID` |

Add secrets under Settings, Secrets and variables, Actions, "Secrets";
add the public key under the "Variables" tab of the same page.

## 1. Installer manifest key (ed25519)

The setup app downloads `manifest.json` and `manifest.json.sig`, checks the
signature with the public key compiled into the binary, then checks the
SHA-256 and size of every file against the manifest before moving it into
place. A release without a valid signature is refused by every installer
that has a key.

### Create the key pair (once, on a trusted machine)

Either with the installer itself:

    cargo run -p valkyr-installer -- keygen

which prints `secret <64 hex digits>` and `public <64 hex digits>`, or with
OpenSSL 3:

    openssl genpkey -algorithm ed25519 -out valkyr-release.pem
    openssl pkey -in valkyr-release.pem -pubout -outform DER | tail -c 32 | od -An -v -tx1 | tr -d ' \n'

### Store it

- Private key: repository secret `VALKYR_SIGNING_KEY`, holding either the
  64 hex digit seed from `keygen` or the whole PEM file. It lives only
  there (and in an offline backup you control, for example a password
  manager). Never commit it, never paste it into an issue or a log.
- Public key: repository variable `VALKYR_RELEASE_PUBKEY` (64 hex digits).
  The workflow passes it to `cargo build` and the installer compiles it in.
  You may also commit it to `installer/keys/release.pub`; the variable wins
  when both are set.

The release job derives the public key from the secret and fails if it does
not match `VALKYR_RELEASE_PUBKEY`, so a mismatched pair cannot ship.

### Without the secret

`manifest.json` is published unsigned and the workflow warns. Installers
built without a key refuse to install unless started with
`--allow-unsigned`; they still verify every file hash.

### Rotating the key

Generate a new pair, update both the secret and the variable, and publish a
release. Installers already on users' machines carry the old key: they
accept the new release only after the user downloads the new setup app.
Keep the old private key until you are sure nobody needs a repair of an
older version.

### Development key

`installer/keys/dev.key` and `installer/keys/dev.pub` are a public test key
pair, clearly marked, used by unit tests and local end to end runs. Only
builds with `--features dev-key` trust it, and such builds show a red
"Development key" note in the window. Never enable that feature for a
release. Local test:

    python packaging/make-manifest.py stage --target x86_64-pc-windows-msvc --build-dir target/debug --out dist/stage
    python packaging/make-manifest.py payload --target x86_64-pc-windows-msvc --stage dist/stage --out dist/payload
    python packaging/make-manifest.py merge --version 0.0.0-dev --out dist/payload/manifest.json dist/payload/manifest-*.json
    cargo run -p valkyr-installer --features dev-key -- sign --key installer/keys/dev.key dist/payload/manifest.json
    cargo run -p valkyr-installer --features dev-key -- --payload dist/payload

## 2. Windows Authenticode

You need a code signing certificate as a `.pfx` file (an OV or EV
certificate from a certificate authority; EV certificates on hardware
tokens cannot be exported and need a cloud signing service instead).

1. Encode it: `base64 -w0 valkyr-codesign.pfx > pfx.b64` (PowerShell:
   `[Convert]::ToBase64String([IO.File]::ReadAllBytes('valkyr-codesign.pfx'))`).
2. Secret `WINDOWS_CERT_PFX`: the base64 text.
3. Secret `WINDOWS_CERT_PASSWORD`: the PFX password.

The workflow signs `valkyr-server.exe`, `valkyr.exe`, `valkyr_ffi.dll` and
the setup app with `signtool sign /fd SHA256 /tr http://timestamp.digicert.com
/td SHA256` before packaging, then signs the MSI. The PFX is written to the
runner's temp folder and deleted after use.

## 3. Apple signing and notarization

Requires an Apple Developer Program membership.

1. In the Apple developer portal create a "Developer ID Application" and a
   "Developer ID Installer" certificate. Export both (with private keys)
   from Keychain Access into one `.p12` file with a password.
2. Secret `MACOS_CERT_P12`: `base64 -i valkyr-apple.p12` output.
3. Secret `MACOS_CERT_PASSWORD`: the `.p12` password.
4. Secret `MACOS_APP_IDENTITY`: the application identity name, for example
   `Developer ID Application: Your Name (TEAMID)`.
5. Secret `MACOS_INSTALLER_IDENTITY`: for example
   `Developer ID Installer: Your Name (TEAMID)`.
6. In App Store Connect, Users and Access, Integrations, create an API key
   with the Developer role. Secrets `APPLE_API_KEY_P8` (the contents of the
   downloaded `AuthKey_XXXX.p8`), `APPLE_API_KEY_ID` (the key id) and
   `APPLE_API_ISSUER_ID` (the issuer id shown on that page).

The workflow imports the certificates into a temporary keychain, signs the
binaries with the hardened runtime (`codesign --options runtime
--timestamp`), signs the `.pkg` with the installer identity, signs the
`.dmg`, then submits the `.pkg`, `.dmg` and setup app zip with `xcrun
notarytool submit --wait` and staples the tickets to the `.pkg` and `.dmg`.

## 4. Provenance

Independently of the secrets above, every asset and the container image get
a build provenance attestation (`actions/attest-build-provenance`). Verify
with:

    gh attestation verify valkyr-windows-x64.msi --repo kwy404/valkyr
    gh attestation verify oci://ghcr.io/kwy404/valkyr-server:latest --repo kwy404/valkyr

and check any download against `SHA256SUMS`.
