# Contributing to valkyr

Thank you for helping. Bug reports, detection gaps with a reproducible case, integrations, translations and documentation fixes are all welcome. For vulnerabilities, follow [SECURITY.md](SECURITY.md) instead of opening an issue.

## Ground rules

- **Principles first.** valkyr stays user mode only (no kernel driver, no admin rights, no boot component), privacy first, server authoritative and engine agnostic. Changes that scan players' unrelated files, processes or personal data, or that let client signals decide a verdict on their own, will not be merged.
- **Explainable and configurable.** A new detector names its rule id, writes the measured values and the limits into its flag, takes its thresholds from the config, and has a default evidence weight in `trust.rs`.
- **Measured.** A detector change comes with tests and, when it changes detection or false positives, with a rerun of the simulator evaluation.
- **Original work.** Do not copy code, names, logos or wording from other anti-cheats or games.
- **Plain text.** Code, comments and docs use plain ASCII punctuation: no em or en dashes (use a comma, a colon or parentheses) and no emoji.

## Building and testing

You need Rust 1.81 or newer (the MSRV). Do not use standard library APIs stabilized after 1.81; clippy's `incompatible_msrv` lint helps.

```sh
cargo build                                          # default members
cargo test --workspace                               # every crate, including the trainer and installer
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all                                      # CI runs cargo fmt --all -- --check
cargo doc --no-deps --workspace
cargo test -p valkyr-ffi -- --nocapture              # also compiles and runs the C and C++ examples where a compiler exists
```

On a slow machine, test only the crate you changed with `-p <crate>`. Crate rules: `#![forbid(unsafe_code)]` everywhere except `valkyr-ffi` and `valkyr-sys` (where every `unsafe` block carries a SAFETY comment), and `#![deny(missing_docs)]`. Keep dependencies few and prefer what the workspace already declares.

PostgreSQL storage tests run when `VALKYR_TEST_PG_URL` points at a database (CI starts one):

```sh
cargo test -p valkyr-server --test storage --test webhooks_and_state
```

`docs/openapi.json` and `docs/schemas` are checked against the code by `cargo test -p valkyr-server --test docs`: when you add or change a route or a payload, update them in the same change.

## Simulation and evaluation

```sh
cargo run -p valkyr-sim --release -- eval      # rewrites the generated block of examples/sim/RESULTS.md and docs/data/eval.json
cargo run -p valkyr-sim --release -- demo      # docs/data/demo.json for the website
cargo run -p valkyr-sim --release -- ml-demo   # docs/data/ml-demo.json for the website
cargo bench -p valkyr-core --bench tick        # cost per player per tick
```

The simulator is deterministic: the same seed gives the same numbers. Commit regenerated data together with the change that caused it, and say in the pull request which numbers moved and why.

## Training the sequence aim model

```sh
cargo run -p valkyr-train --release -- --seed 20261204
```

This regenerates `crates/valkyr-core/models/aim-seq.json`, `crates/valkyr-core/models/drift-reference.json` and `docs/data/ml-eval.json`. Use `--quick` for a smoke test and `--out DIR` or `--no-write` to keep the repository untouched. After a retrain, rerun the simulator evaluation. Details: [tools/valkyr-train/README.md](tools/valkyr-train/README.md).

## Website

The site in `docs/` is generated; do not edit files there by hand.

```sh
cd site && npm ci && cd ..                   # once: installs the icon set used at build time
node scripts/build-site.mjs                  # build docs/
node scripts/build-site.mjs --check          # fail if docs/ is out of date (CI runs this)
node scripts/serve.mjs 4173                  # preview at http://127.0.0.1:4173/valkyr/
```

The build reads `CHANGELOG.md`, `docs/openapi.json`, `docs/schemas`, `docs/config.example.toml`, `docs/data/*.json` and the integration READMEs, so rebuild the site after changing any of them.

## Translations

The website is available in English, Portuguese (Brazil), Spanish and Japanese. The workflow is described in [site/i18n/README.md](site/i18n/README.md):

- Interface strings live in `site/i18n/<lang>.json`; keep every key and every `{placeholder}`, and set `"untranslated": false` in `_meta` when a file is complete.
- Documentation prose lives in `site/content/<lang>/docs/<slug>.md`; copy the English file, translate the front matter and body, keep code blocks, config keys, endpoint paths and `@gen` or `@include` lines unchanged, and keep the file name.
- Braces in prose must sit inside backticks; titles stay under 60 characters and descriptions under 155.
- Translations should read naturally, not word for word. Code, API names and numbers stay identical.

The repository READMEs follow the same rule: `README.pt.md`, `README.es.md` and `README.ja.md` are full translations of `README.md` with the same language line at the top.

## Commits and pull requests

- One logical change per commit, with a short imperative subject in plain English (for example "Add a fire rate tolerance per weapon"), and a body that explains why when it is not obvious.
- Keep pull requests focused. Describe what changed, how you tested it, and any change in the evaluation numbers.
- Make sure `cargo fmt`, `cargo clippy` and `cargo test` pass, and `node scripts/build-site.mjs --check` if you touched anything the site reads.
- Add a line under "Unreleased" in [CHANGELOG.md](CHANGELOG.md) for user visible changes.
- By contributing you agree that your contribution is licensed under MIT OR Apache-2.0, as described in the [README](README.md#license).

## Integrations

Bridges in `integrations/` run only on the operator's own game server. They must never run on players' machines, read game client memory, or interact with or work around a game's own anti-cheat, and they must follow the rules each game sets for server operators. Mark anything not run against the real game server as an untested example.

## Code of conduct

Be respectful and constructive. Assume good faith, critique code and ideas rather than people, and keep discussions on topic. Harassment, personal attacks and discrimination are not tolerated in issues, pull requests or any other project space. Do not post working cheats, cheat sources or instructions to cheat in a specific game. Maintainers may edit or remove content and block participants who do not follow these expectations. Report problems privately to the maintainer through a GitHub security advisory or the contact on the maintainer's profile.
