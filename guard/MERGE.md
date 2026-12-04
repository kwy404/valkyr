# Merging into the main valkyr repository

Every crate under `crates/` is laid out to move to `valkyr/crates/`
unchanged, and every document under `docs/` to `valkyr/docs/`.

## 1. Copy

```sh
cp -r crates/valkyr-* ../valkyr/crates/
cp docs/*.md ../valkyr/docs/
cp .github/workflows/driver.yml .github/workflows/ebpf.yml \
   .github/workflows/driver-sign.yml .github/workflows/companion.yml \
   ../valkyr/.github/workflows/
```

Merge the jobs of `.github/workflows/ci.yml` into the existing `ci.yml`
instead of copying it (it checks out two repositories, which is no longer
needed), and change `kwy404/valkyr-guard` to `kwy404/valkyr` in the usage
comment of `driver-sign.yml` and in `docs/sign-and-ship.md`.

## 2. Workspace manifest

Add to `members` (not to `default-members`, so `cargo build` at the root
stays fast and does not need GTK or WebKit on Linux):

```toml
    "crates/valkyr-sensor-proto",
    "crates/valkyr-driver-identity",
    "crates/valkyr-tiers",
    "crates/valkyr-ipc",
    "crates/valkyr-agent",
    "crates/valkyr-tray",
    "crates/valkyr-scan",
```

Add a new `exclude` list (each has its own toolchain and target):

```toml
exclude = [
    "crates/valkyr-guard-kmdf",
    "crates/valkyr-guard-ebpf",
]
```

Add to `[workspace.dependencies]`:

```toml
valkyr-sensor-proto = { path = "crates/valkyr-sensor-proto", version = "0.1.0", default-features = false }
valkyr-driver-identity = { path = "crates/valkyr-driver-identity", version = "0.1.0" }
valkyr-tiers = { path = "crates/valkyr-tiers", version = "0.1.0" }
valkyr-ipc = { path = "crates/valkyr-ipc", version = "0.1.0" }
valkyr-scan = { path = "crates/valkyr-scan", version = "0.1.0" }
```

`valkyr-sensor-proto` is `no_std` and inherits `sha2` and
`ed25519-dalek` from the workspace. The kernel driver path depends on it,
so after the merge it inherits them from the main manifest; with default
features on there, the driver would pull in `std` and fail to build.
Change the two main entries to:

```toml
sha2 = { version = "0.10", default-features = false }
ed25519-dalek = { version = "2", default-features = false }
```

and add `features = ["std"]` to each existing crate that uses them
(`valkyr-core`, `valkyr-client`, `valkyr-server`; for `ed25519-dalek` add
`"fast"` too if it signs or verifies often). The new crates from this
repository already enable what they need.

## 3. Path dependencies

The kernel crates point at `../valkyr-sensor-proto` and
`../valkyr-driver-identity`, which stay correct after the copy. The
workspace manifest of this repository points at `../valkyr/crates/...` for
`valkyr-core`, `valkyr-client` and `valkyr-sys`; after the merge those
entries already exist in the main manifest.

## 4. Check

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
