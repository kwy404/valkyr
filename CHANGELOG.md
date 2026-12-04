# Changelog

All notable changes to valkyr are listed here. The format follows the usual "Keep a Changelog" layout and the project uses semantic versioning.

## 0.1.3 (2026-12-04)

- Fixed: the Windows setup and the installer window had no icon. The exe now carries the valkyr icon, and the window shows it in the title bar and the taskbar on Windows and Linux.
- The deb and rpm packages install a desktop entry and the valkyr icon in every size, and the macOS disk image has a volume icon.
- Fixed: the macOS disk image step could fail when the system still held the image ("Resource busy"). It now retries.
- The 0.1.2 fix ships here: the installer window installs a release whose manifest is not signed yet and checks every file against its SHA-256 hash.

## 0.1.2 (2026-12-04)

- Fixed: the Windows setup stopped on the components page with "this build has no release key" because the release manifest is not signed yet. The installer window now installs such a release, checks every file against its SHA-256 hash in the manifest, shows that the build is unsigned and says so on the last page. The command line still needs --allow-unsigned.

## 0.1.1 (2026-12-04)

The 0.1.0 tag built no installers; this release ships them.

- Fixed: the Windows MSI did not build with WiX 4, which rejects automatic component GUIDs when the key path is a registry value. Each component now has a fixed GUID.
- Fixed: the macOS pkg stopped before productbuild on the bash that ships with macOS when no signing identity was set.
- The release workflow can run by hand as a dry run that builds every artifact as version 0.0.0 and publishes nothing.
- Website: no horizontal scrolling at any width, hyphenated words never split, even comparison table columns, reworked integration cards and every visible string in English, Portuguese, Spanish and Japanese, checked at build time.
- Translated READMEs in Portuguese, Spanish and Japanese.
- Rust 1.87 or newer.

## 0.1.0 (2026-12-04)

The first version. Rust 1.87 or newer.

### Engine (valkyr-core)

- Event model in meters and degrees for frames, shots, abilities, economy, items, sounds, spawns, profiles, decoys, match end, client reports and server truth state.
- Movement and view detectors: speed with latency allowance, teleport, fly, jump height, noclip through declared colliders, ground spoofing, bunny hop scripts, invalid values, pitch range and spin bots.
- Combat detectors: fire rate and cooldowns from a weapon table, lag compensated hit validation, range, hits through walls and silent aim.
- Aim detectors: snaps, trigger bots, reaction times, a logistic aim model on 14 features and population outliers per skill bracket.
- Sequence aim model `aim.seq`: a small 1D temporal convolution network (3841 weights, 15 channels per tick) with Platt calibration, a per match aggregate and attribution of the windows and channels behind each flag.
- Information advantage detectors (hidden tracking, pre aim, paths toward hidden enemies) and honeypot decoys.
- Network detectors: replayed frames, clock regression, time scale (speed hack), packet rate, fake lag and macro timing.
- Economy invariants (negative balance, ceiling, gain, rate, desync, duplicated items) and server truth state checks.
- Opt in account checks: smurf detection, behavior based alts, account links with salted hashes and ban evasion on gameplay fingerprints.
- Bayesian trust ledger with evidence decay, per rule saturation, grouped correlated rules, explanations per verdict and a policy with log, review, shadow queue, kick and restrict; permanent bans off by default; enforcement needs two independent rules.
- Visibility helpers: culling, sound culling, position fuzzing, delayed positions and decoy placement.
- Deterministic recording and replay, evidence bundles, custom rules, a community review board with juror accuracy and collusion detection, and a label store for training from review outcomes.

### Service (valkyr-server and the valkyr CLI)

- HTTP JSON API v1 documented in OpenAPI 3.1 with JSON Schemas for every webhook body.
- Bearer keys with roles (ingest, read, review, moderator, admin), per key rate limits and idempotency keys.
- One engine per match plus a global trust ledger, verdict history and an enforcement queue with a cursor.
- Client heartbeat sessions verified on the server.
- Moderation: warnings, kicks, scoped bans (global, game, server, league), shadow bans, ban waves, appeals with uphold, overturn or reduce, and an optional appeal jury.
- Signed webhooks (HMAC-SHA256) for verdicts, actions, reviews, moderation events and guard signals, in JSON or chat friendly format, with retries.
- Ed25519 signed guard signals from valkyr-guard, capped as hints.
- Live Server-Sent Events stream, Prometheus metrics, an append only audit log and a review jury web page.
- Storage on SQLite (default), PostgreSQL or JSON files, with embedded migrations and `valkyr migrate`.
- CLI: `valkyr init`, `run`, `migrate`, `simulate`, `verify-webhook` and `review`.

### Client (valkyr-client and valkyr-sys)

- Session protocol with per session ed25519 keys, server nonces, counters and key rotation.
- Integrity manifest of the game's own files and an in memory code section watch.
- Tamper signals (debugger, hardware breakpoints, timing, hypervisor hint, preload environment, clock) and opt in module and overlay checks that send only hashes.
- Protected values and canaries against memory editing.
- No unsafe code in the client crate; the audited OS calls in valkyr-sys look at the current process only.

### Bindings and integrations

- C ABI (`valkyr-ffi`) with the `valkyr.h` header, and bindings for C++ (header only, usable in Unreal), C# (Unity and .NET) and Godot 4.
- Server side bridges for Counter-Strike 2 (CounterStrikeSharp), Minecraft (Paper), Rust (Oxide), Garry's Mod, FiveM, Dota 2 custom games and a generic HTTP bridge.

### Evaluation and tools

- Deterministic match simulator with honest archetypes and 16 cheat types, an evaluation with detection rates, time to detection, false positives per 1000 honest player matches and ROC curves, published in `docs/data/eval.json`.
- `valkyr-train`: a seeded, deterministic trainer and held out evaluator for the sequence aim model, published in `docs/data/ml-eval.json`.
- Benchmark of the engine cost per player per tick.

### Distribution

- Branded user mode setup app with a signed release manifest, repair, update and uninstall, in four languages.
- MSI, pkg, dmg, deb, rpm, AppImage, archives and a container image, with SHA256SUMS and build provenance.
- Website with documentation in English, Portuguese, Spanish and Japanese.
- Documentation: README, threat model, privacy, security policy and contributing guide.
