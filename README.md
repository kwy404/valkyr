**English** | [Portugues](README.pt.md) | [Espanol](README.es.md) | [Japanese](README.ja.md)

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="assets/banner-light.svg">
    <img src="assets/banner-light.svg" alt="valkyr: open anti-cheat for every game. Server first; client and kernel tiers are optional." width="100%">
  </picture>
</p>

<p align="center">
  <a href="https://github.com/kwy404/valkyr/actions/workflows/ci.yml"><img src="https://github.com/kwy404/valkyr/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://crates.io/crates/valkyr-core"><img src="https://img.shields.io/crates/v/valkyr-core.svg" alt="crates.io valkyr-core"></a>
  <a href="https://docs.rs/valkyr-core"><img src="https://img.shields.io/docsrs/valkyr-core" alt="docs.rs"></a>
  <a href="#license"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg" alt="License: MIT OR Apache-2.0"></a>
  <img src="https://img.shields.io/badge/MSRV-1.82-orange.svg" alt="MSRV 1.82">
</p>

**valkyr is an open source anti-cheat for multiplayer games, written in Rust.** It does server side cheat detection: your game server streams what already happens in a match (movement, shots, abilities, economy, items) and valkyr answers with explainable verdicts built from physics checks, aim forensics, a small machine learning aim model and a Bayesian trust score. It runs in user mode only, with no kernel driver, no boot component and no admin rights, and it works with any engine through a Rust library, a C ABI or an HTTP API.

Website and docs: https://kwy404.github.io/valkyr/

> Status: version 0.1.0 is not tagged yet. Everything in this README describes the code on `main`. Download links point at the release assets the release workflow publishes once the first tag exists; until then, build from source (see [Quick start](#quick-start)).

## Contents

- [Why valkyr](#why-valkyr)
- [Principles](#principles)
- [Protection tiers](#protection-tiers)
- [Quick start](#quick-start)
- [Rust library](#rust-library)
- [Engines and integrations](#engines-and-integrations)
- [Architecture](#architecture)
- [Detectors](#detectors)
- [Machine learning aim model](#machine-learning-aim-model)
- [Evaluation](#evaluation)
- [Comparison by category](#comparison-by-category)
- [When valkyr is not enough](#when-valkyr-is-not-enough)
- [Adoption path](#adoption-path)
- [Bans, appeals and community review](#bans-appeals-and-community-review)
- [Server API and webhooks](#server-api-and-webhooks)
- [Client SDK and privacy](#client-sdk-and-privacy)
- [Installers and packages](#installers-and-packages)
- [Benchmarks](#benchmarks)
- [Compatibility](#compatibility)
- [Workspace layout](#workspace-layout)
- [FAQ](#faq)
- [Website](#website)
- [License](#license)

## Why valkyr

Most anti-cheat products are closed, expensive, tied to one platform, or ask players to install a kernel driver they cannot inspect. Many communities that run their own servers get none of them. valkyr is for:

- **Indie studios** that ship a multiplayer game without a budget for a commercial anti-cheat.
- **Private and community servers** (survival, sandbox, shooters) whose operators control the server but not the client.
- **Roleplay communities** that need economy, item and teleport checks more than aim checks.
- **Leagues and tournaments** that want evidence they can show to players and referees.
- **Larger studios** that want an auditable server side layer next to the client anti-cheat they already run.

What it solves:

- Detects the cheats that leave traces in what the server already knows: speed hacks, fly, teleport, noclip, bunny hop scripts, rapid fire, blatant and partly humanized aimbots, trigger bots, silent aim, hits through walls, replayed packets, clock manipulation, duplicated items and impossible economy changes.
- Explains every flag with the rule, the measured value and the limit, so a moderator can check it and a player can appeal it.
- Never trusts the client. The game server stays the authority, and client side signals only add weight.
- Gives the server tools to send less: visibility culling, sound culling, position fuzzing and honeypot decoys, so a wallhack has less to show.

## Principles

- **User mode only.** valkyr itself never installs a kernel driver, never needs admin rights, has no boot component and never scans the player's unrelated files, processes or personal data. The optional kernel tier lives in a separate project and is opt in for the player (see [Protection tiers](#protection-tiers)).
- **Privacy first.** Everything the optional client SDK sends is listed field by field in [PRIVACY.md](PRIVACY.md): random per session keys, hashes of the game's own build and files, and a handful of yes or no tamper states. No hardware identifiers, no user names, no process lists, no screenshots.
- **Honest threat model.** Anything on the player's machine can be bypassed by its owner. The server is the authority; client signals are hints that raise suspicion slightly and never decide on their own. [THREAT-MODEL.md](THREAT-MODEL.md) says what valkyr stops and what no system stops.
- **Engine agnostic.** Events are plain JSON or Rust structs in meters and degrees. Unity, Unreal, Godot, Bevy or a custom engine all speak the same API.
- **Explainable verdicts.** Every flag names its rule, the observed values and the limits; every verdict lists how much each rule contributed to the posterior.
- **Configurable thresholds.** Every limit and every rule weight is a field in `valkyr.toml` or `valkyr_core::Config`.
- **No automatic permanent bans by default.** The policy has no `ban` threshold unless you set one, kick and stronger actions need evidence from at least two independent rules, evidence decays with a 30 minute half life, and automatic bans from the server are temporary unless you configure otherwise.

## Protection tiers

| Tier | Where it runs | Required | What it is |
|---|---|---|---|
| Server | Your game server and the valkyr service | Yes, this is the defense | `valkyr-core` detectors, trust ledger and policy; `valkyr-server` HTTP API, moderation, review jury and webhooks; culling and decoy helpers. |
| Client | Inside the game process, user mode | Optional | `valkyr-client`: signed heartbeats, integrity manifest of the game's own files, protected values and a few tamper signals. Raises the cost of casual cheats and adds low weight hints. |
| Kernel | Player's operating system | Optional, player opt in | Not part of this repository. Only through the separate [valkyr-guard](#valkyr-guard) component (or a third party client anti-cheat you already ship). valkyr never requires a driver. |

The server tier works alone. A missing client or kernel tier never bans anybody.

<a id="valkyr-guard"></a>
**valkyr-guard** is a separate project with the client and kernel side layers: a real time user mode scanner (`valkyr-scan`), a local agent, a tray companion app with a consent screen in four languages, and optional kernel sensors (a Windows KMDF driver, a Linux eBPF sensor and a macOS Endpoint Security design). The kernel sensor is off by default; the player turns it on from the companion app and can remove it with one click, and it runs only while a protected game runs. Its findings reach valkyr-server as Ed25519 signed envelopes on `POST /v1/guard/signals` and become `client.guard.*` hints; a verdict built only from client evidence stays at `review` unless the operator lists a signal type as strong. valkyr-guard publishes source and unsigned builds only: a studio that wants the kernel tier signs and ships its own driver.

## Quick start

1. **Download** the server for your platform from [Releases](https://github.com/kwy404/valkyr/releases/latest). Every asset keeps the same name across versions:

   | Platform | Setup app | Package | Archive |
   |---|---|---|---|
   | Windows x64 | `valkyr-setup-windows-x64.exe` | `valkyr-windows-x64.msi` | `valkyr-x86_64-pc-windows-msvc.zip` |
   | Windows arm64 | `valkyr-setup-windows-arm64.exe` | `valkyr-windows-arm64.msi` | `valkyr-aarch64-pc-windows-msvc.zip` |
   | macOS Apple silicon | `valkyr-setup-macos-arm64.zip` | `valkyr-macos-arm64.pkg`, `valkyr-macos-arm64.dmg` | `valkyr-aarch64-apple-darwin.tar.gz` |
   | macOS Intel | `valkyr-setup-macos-x64.zip` | `valkyr-macos-x64.pkg`, `valkyr-macos-x64.dmg` | `valkyr-x86_64-apple-darwin.tar.gz` |
   | Linux x64 | `valkyr-setup-linux-x64` | `valkyr-linux-x64.deb`, `.rpm`, `.AppImage` | `valkyr-x86_64-unknown-linux-gnu.tar.gz` |
   | Linux arm64 | `valkyr-setup-linux-arm64` | `valkyr-linux-arm64.deb`, `.rpm`, `.AppImage` | `valkyr-aarch64-unknown-linux-gnu.tar.gz` |
   | Docker | | `ghcr.io/kwy404/valkyr-server` | |

   ```sh
   curl -LO https://github.com/kwy404/valkyr/releases/latest/download/valkyr-x86_64-unknown-linux-gnu.tar.gz
   tar xzf valkyr-x86_64-unknown-linux-gnu.tar.gz && cd valkyr-*-x86_64-unknown-linux-gnu
   ```

   Or build from source with Rust 1.82 or newer: `cargo build --release -p valkyr-server --bins` (binaries `valkyr` and `valkyr-server` in `target/release`).

2. **Create a config and start the server.**

   ```sh
   valkyr init     # writes valkyr.toml with five fresh random keys (ingest, read, review, moderator, admin)
   valkyr run      # listens on 127.0.0.1:7420
   ```

3. **Send events.** Your game server posts telemetry with the `ingest` key from `valkyr.toml` (the key of the `game-server` entry). This batch moves player 7 by one meter every 50 ms, 20 m/s against a 7 m/s limit:

   ```sh
   INGEST_KEY=vk_...   # from valkyr.toml
   python3 -c 'import json; print(json.dumps({"events": [{"type": "frame", "player": 7, "seq": i + 1, "client_time_ms": i * 50, "server_time_ms": i * 50 + 30, "position": {"x": i, "y": 0, "z": 0}, "yaw": 0, "pitch": 0, "on_ground": True, "jump": False} for i in range(200)]}))' > batch.json
   curl -s -X POST http://127.0.0.1:7420/v1/matches/m1/events \
     -H "Authorization: Bearer $INGEST_KEY" -H "Content-Type: application/json" \
     --data-binary @batch.json
   ```

4. **See the verdict.** The response holds every verdict of the batch. Each one explains itself (shortened):

   ```json
   {"accepted":200,"verdicts":[{"player":7,"flags":[{"rule":"movement.speed","category":"movement",
     "summary":"averaged 20.00 m/s over 1000 ms, limit 7.70 m/s with tolerance",
     "evidence":[{"name":"speed","observed":20.0,"limit":7.7,"unit":"m/s"}]}],
     "probability":0.712,"action":"review","reason":"review: probability 0.712 from 1 rule(s) (movement.speed)"}]}
   ```

   One rule alone reaches `review` at most: kick and stronger actions need a second independent rule. Read the player later with the `read` key: `curl -H "Authorization: Bearer $READ_KEY" http://127.0.0.1:7420/v1/players/7/trust`.

5. **Add a webhook.** In `valkyr.toml`, uncomment the `[[webhooks]]` block that `valkyr init` wrote (it already holds a random secret), point `url` at your receiver and restart. Every delivery is signed; see [Server API and webhooks](#server-api-and-webhooks) for the verification code.

The same steps are on the website: [Quick start](https://kwy404.github.io/valkyr/docs/quick-start.html). For Docker: `docker run -p 7420:7420 -v ./valkyr.toml:/etc/valkyr/valkyr.toml ghcr.io/kwy404/valkyr-server` with `bind = "0.0.0.0:7420"` and `state_dir = "/var/lib/valkyr"` in the mounted file.

## Rust library

A Rust game server can embed the engine directly, with no service in between:

```sh
cargo add valkyr-core
```

```rust
use valkyr_core::{Action, Config, Engine, Event, Frame, Vec3};

fn main() {
    // Defaults are tuned for a shooter; every threshold is a public field.
    let mut config = Config::default();
    config.movement.max_speed = 7.0; // meters per second
    config.trust.policy.kick = Some(0.97); // posterior probability
    let mut engine = Engine::new(config);

    // Player 7 covers 1 m every 50 ms: 20 m/s against a 7 m/s limit.
    for i in 0..200u64 {
        let frame = Frame {
            player: 7,
            seq: i + 1,
            client_time_ms: i * 50,
            server_time_ms: i * 50 + 30,
            position: Vec3::new(i as f64, 0.0, 0.0),
            yaw: 0.0,
            pitch: 0.0,
            on_ground: true,
            jump: false,
        };
        for verdict in engine.ingest(&Event::Frame(frame)) {
            for flag in &verdict.flags {
                println!("{}: {}", flag.rule, flag.summary);
            }
            println!("  -> {:?} ({})", verdict.action, verdict.reason);
        }
    }

    let report = engine.trust(7, 10_000);
    println!("trust {:.1} / 100, action {:?}", report.trust, report.action);
    // One rule alone never enforces: kick and above need two distinct rules.
    assert!(matches!(report.action, Action::Log | Action::Review | Action::ShadowQueue));

    // Everything a reviewer needs, as JSON.
    let bundle = engine.evidence(7, 10_000, None);
    println!("{} flags in the evidence bundle", bundle.flags.len());
}
```

Output (the evidence of one rule saturates at three times its weight, so the probability stops at 0.713):

```text
movement.speed: averaged 20.00 m/s over 500 ms, limit 7.70 m/s with tolerance
  -> None (no action: probability 0.092 from 1 rule(s) (movement.speed))
movement.speed: averaged 20.00 m/s over 1000 ms, limit 7.70 m/s with tolerance
  -> Log (log: probability 0.333 from 1 rule(s) (movement.speed))
movement.speed: averaged 20.00 m/s over 1000 ms, limit 7.70 m/s with tolerance
  -> Review (review: probability 0.712 from 1 rule(s) (movement.speed))
...
trust 28.8 / 100, action Review
5 flags in the evidence bundle
```

Other entry points: `Engine::set_world` (level colliders and occluders for line of sight), `Engine::detect` (raw flags without the ledger), `Engine::judge`, `Engine::match_reports`, `Engine::start_recording` and `Recording::replay` (the engine reads no clock and no random source, so a recording replays to the same verdicts), `valkyr_core::visibility` (culling, audibility, position fuzzing, decoy placement) and `valkyr_core::review::ReviewBoard` (jury). See [the Rust SDK guide](https://kwy404.github.io/valkyr/docs/sdk-rust.html) and the crate docs.

## Engines and integrations

| Engine or language | How | Status | Guide |
|---|---|---|---|
| Rust (Bevy, custom) | `valkyr-core` in process | tested | [sdk-rust](https://kwy404.github.io/valkyr/docs/sdk-rust.html) |
| C, any engine with a C ABI | `valkyr-ffi` (`cdylib` and `staticlib`) and [`valkyr.h`](crates/valkyr-ffi/include/valkyr.h) | compiled and run with MSVC by `cargo test -p valkyr-ffi` | [bindings/c](bindings/c/README.md), [sdk-c](https://kwy404.github.io/valkyr/docs/sdk-c.html) |
| C++ and Unreal Engine | header only C++17 RAII wrapper `valkyr.hpp`, no exceptions | compiled and run with MSVC; Unreal notes not built inside an Unreal project | [bindings/cpp](bindings/cpp/README.md), [sdk-cpp](https://kwy404.github.io/valkyr/docs/sdk-cpp.html) |
| C#, Unity and .NET | single file P/Invoke wrapper `Valkyr.cs` | compiled and smoke tested on .NET Framework 4.8.1; Unity example untested | [bindings/csharp](bindings/csharp/README.md), [sdk-csharp](https://kwy404.github.io/valkyr/docs/sdk-csharp.html) |
| Godot 4 | GDScript bridge to valkyr-server over HTTP on the dedicated server | untested example | [bindings/godot](bindings/godot/README.md), [sdk-godot](https://kwy404.github.io/valkyr/docs/sdk-godot.html) |
| Anything that speaks HTTP | JSON API of valkyr-server | protocol description and curl examples | [integrations/http-bridge](integrations/http-bridge/README.md) |

Start with [Your own game](https://kwy404.github.io/valkyr/docs/your-own-game.html) if you write the game server yourself.

### Game integrations

Server side bridges for existing games, in [`integrations/`](integrations/README.md). Each one runs only on the operator's own game server; none runs on players' machines, reads game client memory or interacts with a game's own anti-cheat.

| | Game | Bridge | Status | Guide |
|---|---|---|---|---|
| Shooter | Counter-Strike 2 | CounterStrikeSharp plugin (C#, .NET 8) | untested example, unit conversion compiled and tested | [guide](https://kwy404.github.io/valkyr/docs/games/cs2-counterstrikesharp.html), [source](integrations/cs2-counterstrikesharp/README.md) |
| Sandbox | Minecraft (Paper) | Paper plugin (Java 21) | untested example | [guide](https://kwy404.github.io/valkyr/docs/games/minecraft-paper.html), [source](integrations/minecraft-paper/README.md) |
| Survival | Rust (Oxide/uMod) | Oxide plugin (C#) | untested example | [guide](https://kwy404.github.io/valkyr/docs/games/rust-oxide.html), [source](integrations/rust-oxide/README.md) |
| Sandbox | Garry's Mod | server side Lua addon | untested example | [guide](https://kwy404.github.io/valkyr/docs/games/garrysmod.html), [source](integrations/garrysmod/README.md) |
| Roleplay | GTA V (FiveM) | server resource (Lua) | untested example | [guide](https://kwy404.github.io/valkyr/docs/games/fivem.html), [source](integrations/fivem/README.md) |
| MOBA | Dota 2 custom games | custom game VScript (Lua), custom games only | untested example | [guide](https://kwy404.github.io/valkyr/docs/games/dota2-custom-games.html), [source](integrations/dota2-custom-games/README.md) |
| Any | Any game with HTTP | plain HTTP and JSON | protocol description | [guide](https://kwy404.github.io/valkyr/docs/games/http-bridge.html), [source](integrations/http-bridge/README.md) |

"Untested example" means the code follows the platform's documented API but has not been run against the real game server yet; each README lists what to verify.

A larger catalog lives in the separate [valkyr-integrations](https://github.com/kwy404/valkyr-integrations) project: 48 entries across game engines (Unity, Godot, Unreal, Bevy, Roblox), SDKs (Node.js, Python, Go, Java, .NET), Source and GoldSrc servers, Minecraft Java and Bedrock servers and proxies, survival games, roleplay frameworks and league match webhooks, each with install steps in four languages and a status label (tests pass, compile checked, untested on a real server, or documentation only).

## Architecture

```text
 game client                       game server (authority)                       valkyr
+---------------------+   input   +---------------------------+   events    +----------------------------------+
| game                |---------->| simulation, hit checks    |------------>| valkyr-core Engine               |
|  + valkyr-client    |           |  + bridge, SDK or library |  (HTTP or   |  movement  view  combat  aim     |
|    (optional)       |           |                           |  in process)|  info  network  economy  state   |
+---------------------+           +---------------------------+             |  aim.model  aim.seq  stats       |
     |  signed heartbeats              ^          |                         |             | flags              |
     |  (hints, relayed by             |          |  culled state           |             v                    |
     |   the game server)              |          |  (what the client may   |  trust ledger (Bayesian, decay)  |
     +-------------------------------->+          |   see or hear)          |             | verdicts           |
                                       |          v                         |             v                    |
     valkyr-guard (separate, opt in)   |     game client                    |  policy: log, review,            |
     signed guard signals (hints) -----+-----------------------------------> |  shadow_queue, kick, restrict    |
                                       |                                    +-------------+--------------------+
                                       |  actions (poll GET /v1/actions                   |
                                       +---- or webhooks)                                 v
                                                                 webhooks, action queue, bans and appeals,
                                                                 review jury, audit log, SSE stream, metrics
```

## Detectors

Every flag carries a rule id. Defaults below come from `valkyr_core::Config::default()`; the weight is the default log likelihood ratio in `trust.rule_llr`. All of them can be changed per game.

| Rule | What it measures | Key defaults | Weight |
|---|---|---|---:|
| `movement.speed` | average horizontal speed over a window, with latency allowance | `max_speed` 7.0 m/s, `speed_tolerance` 0.1, window 500 to 1000 ms | 1.6 |
| `movement.teleport` | position jump without a server authorized spawn | `teleport_distance` 10 m | 2.0 |
| `movement.fly` | airborne longer than gravity allows | `gravity` 20 m/s2, `hover_limit_ms` 450 | 2.2 |
| `movement.jump` | jump higher than possible | `max_jump_height` 1.3 m, `height_tolerance` 0.25 | 1.5 |
| `movement.noclip` | path through declared colliders | `collider_skin` 0.05 m | 2.2 |
| `movement.ground_spoof` | claims to stand on nothing | `ground_spoof_frames` 20 | 0.8 |
| `movement.bhop` | perfectly timed consecutive jumps | `bhop_min_hops` 8, `bhop_perfect_ratio` 0.9 | 1.6 |
| `movement.invalid` | non finite or malformed values | | 2.0 |
| `view.pitch`, `view.spin` | pitch outside range, spin bot rotation | `max_pitch` 90 deg, `spin_degrees` 1800 in 600 ms | 3.0, 2.5 |
| `combat.fire_rate`, `combat.cooldown` | shots or abilities faster than the weapon table | weapon 0: 100 ms, tolerance 8 ms, 3 violations; cooldown tolerance 50 ms | 2.2, 2.0 |
| `combat.hit_invalid`, `combat.range`, `combat.through_wall` | claimed hits outside the rewound hitbox, beyond range, or through walls | rewind up to 400 ms, range 150 m, 3 invalid hits | 1.2, 1.5, 1.2 |
| `combat.silent_aim` | hit on a target far from where the player looked | `silent_aim_deg` 8 | 1.8 |
| `aim.snap` | large view snaps right before a shot | at least 12 deg in at most 40 ms, 3 within 60 s | 2.0 |
| `aim.trigger` | fires as soon as the crosshair reaches a target | median delay under 45 ms over at least 8 samples | 2.5 |
| `aim.reaction` | inhuman reaction times | median under 120 ms over at least 8 samples | 2.0 |
| `aim.model` | logistic model on 14 per match aim features | probability 0.97 after 12 target acquisitions | 2.5 |
| `aim.seq` | sequence model on tick by tick view movement (see below) | aggregate 1.77 log odds after 10 windows | 2.0 |
| `stats.outlier`, `aim.outlier` | far from the player's skill bracket | z score 3.0, brackets of 250 rating, 40 samples | 1.2 |
| `info.wallhack` | tracking and pre aiming enemies the player cannot see | score 0.75 over at least 600 hidden frames and 6 appearances | 2.6 |
| `info.decoy` | looking at a honeypot decoy only this player was sent | within 2.5 deg for 8 frames, 2 episodes | 3.5 |
| `network.replay`, `network.clock_regress` | repeated sequence numbers, clock going backwards | replay window 64 | 1.6, 0.6 |
| `network.timescale` | client clock running fast (speed hack) | drift tolerance 4% over 8 s | 2.5 |
| `network.rate` | more packets than the tick rate allows | 90 Hz | 1.0 |
| `network.fake_lag` | held packets released in bursts with an advantage | 4 bursts, ratio 0.65 | 2.0 |
| `network.macro` | machine regular shot timing | entropy under 1.2 bits over 16 shots | 1.5 |
| `economy.negative`, `.ceiling`, `.gain`, `.rate`, `.desync`, `.dupe` | money and item invariants the game declares | per resource rules; balance chain check | 1.5 to 2.5 |
| `state.mismatch`, `state.bounds` | client claim against the server truth (ammo, health, cooldowns) | 3 mismatches in 10 s, tolerance 0.5 or 2% | 1.4, 2.0 |
| `account.smurf`, `account.alt`, `account.linked`, `account.evasion` | opt in account checks | off by default | 0.3 to 0.7 |
| `client.problem`, `client.signal`, `client.guard.*` | client tier hints (heartbeat problems, tamper signals, guard signals) | capped at `review` when alone | 0.3 to 1.0 |

Correlated learned aim signals (`aim.model`, `aim.seq`, `stats.outlier`, `aim.outlier`, `aim.reaction`) form one evidence group: the strongest plus half of the others, capped at 4.5 log odds, counted as one source. The prior is 0.02; the policy acts at probability 0.10 (log), 0.60 (review), 0.85 (shadow queue), 0.97 (kick) and 0.995 (restrict, 1440 minutes), with `ban` off. Full list with summaries: [Detectors](https://kwy404.github.io/valkyr/docs/detectors.html), every option: [Configuration](https://kwy404.github.io/valkyr/docs/configuration.html) and [`docs/config.example.toml`](docs/config.example.toml).

## Machine learning aim model

`aim.seq` is a small 1D temporal convolution network bundled in `valkyr-core` ([`crates/valkyr-core/models/aim-seq.json`](crates/valkyr-core/models/aim-seq.json)). It runs inside the engine with no external runtime.

```text
match ticks (32 Hz) -> windows of 64 ticks before and 16 after each shot or target acquisition
  -> 15 channels per tick (yaw and pitch rate, speed, acceleration, off grid ratio, aim error and its rate,
     visibility, on target, time since appearance, shot, hit)
  -> conv1d 15->16 k5, conv1d 16->16 k5 d2, conv1d 16->16 k3 d2, global mean and max, dense 32->16->1 (3841 weights)
  -> Platt calibration (class balanced) so window log odds read as likelihood ratios
  -> match aggregate: mean of the calibrated window log odds, fires at 1.77 after at least 10 windows
  -> aim.seq flag, combined with rules and statistics in the aim_learned group -> trust ledger
  -> human review outcomes -> labels for the next training run (valkyr_core::learning::LabelStore)
```

Each flag names the windows and the input channels that pushed the score most (occlusion attribution), so a reviewer can see which engagements looked wrong.

Held out results from the trainer, on seeds disjoint from training and validation ([`docs/data/ml-eval.json`](docs/data/ml-eval.json)):

| Measure | Value |
|---|---:|
| Window AUC, aim cheats against honest | 0.959 |
| Player match AUC, aim cheats against honest | 0.8582 |
| Honest player matches over the threshold | 0 of 1408 (0 per 1000, upper 95% bound 1.92) |
| Detected at the threshold: blatant aimbot | 100% |
| Detected at the threshold: triggerbot | 77.8% |
| Detected at the threshold: humanized aimbot | 45.8% |
| Detected at the threshold: low FOV assist | 25.0% |
| Calibration (windows): Brier score, log loss | 0.0728, 0.2384 |
| Inference, single thread, release | about 37.6 us per window |

Reproduce it (deterministic, byte identical model for the same seed on any thread count, about 35 s of work on a 16 thread desktop after the build):

```sh
cargo run -p valkyr-train --release -- --seed 20261204
```

Training details, options and reviewer label input: [tools/valkyr-train/README.md](tools/valkyr-train/README.md) and [ML model](https://kwy404.github.io/valkyr/docs/ml-model.html). The older logistic model `aim.model` (14 standardized features) reaches a test AUC of 0.874 in the simulator.

What it can see: the shape of aim over time (smoothing, overshoot, timing against the crosshair error). What it cannot see: information cheats (wallhack, radar, ESP), anything that never changes how the player aims, and aim assistance subtle enough to sit inside the honest distribution.

## Evaluation

All numbers come from `cargo run -p valkyr-sim --release -- eval` with base seed 20261204 ([`examples/sim/RESULTS.md`](examples/sim/RESULTS.md), [`docs/data/eval.json`](docs/data/eval.json)): 300 mixed matches (7 honest players and 3 cheaters each) and 100 honest only matches of 120 s at 32 Hz with 10 players, after 40 warm up matches. Detection means the trust ledger reached `review` or a stronger action within the match; time to detection (TTD) is measured from the moment the cheat was switched on.

| Cheat | Player matches | Detection (review+) | Any flag | Median TTD |
|---|---:|---:|---:|---:|
| blatant aimbot | 57 | 100.0% | 100.0% | 19.4 s |
| humanized aimbot | 57 | 21.1% | 45.6% | 68.4 s |
| low FOV assist | 57 | 1.8% | 21.1% | 70.9 s |
| triggerbot | 57 | 66.7% | 89.5% | 51.5 s |
| wallhack | 56 | 0.0% | 5.4% | - |
| closet wallhack | 56 | 0.0% | 3.6% | - |
| radar | 56 | 0.0% | 0.0% | - |
| ESP (with decoys) | 56 | 3.6% | 28.6% | 58.4 s |
| speedhack | 56 | 100.0% | 100.0% | 17.0 s |
| fly | 56 | 100.0% | 100.0% | 22.4 s |
| teleport | 56 | 100.0% | 100.0% | 35.1 s |
| bhop script | 56 | 96.4% | 100.0% | 40.4 s |
| fake lag | 56 | 5.4% | 58.9% | 72.9 s |
| replayed frames | 56 | 100.0% | 100.0% | 20.1 s |
| fire rate | 56 | 85.7% | 100.0% | 33.9 s |
| item dupe | 56 | 100.0% | 100.0% | 25.3 s |

False positives on honest players (mixed and honest only matches together):

| Honest archetype | Player matches | Review+ per 1000 | Any flag per 1000 |
|---|---:|---:|---:|
| casual | 517 | 0.0 | 21.3 |
| average | 517 | 0.0 | 40.6 |
| skilled | 517 | 0.0 | 30.9 |
| pro | 517 | 1.9 | 50.3 |
| bad connection | 516 | 0.0 | 52.3 |
| scroll wheel hopper | 516 | 0.0 | 42.6 |
| **all** | **3100** | **0.3** (1 of 3100) | **39.7** |

ROC per detector family (positives: cheaters of the family, negatives: all 3100 honest player matches):

- aim, sequence model aggregate (largest over checkpoints): AUC 0.998
- aim, logistic aim model probability: AUC 0.885
- aim, evidence from `aim.*` rules: AUC 0.800
- network, evidence from `network.*` rules: AUC 0.908
- movement, evidence from `movement.*` rules: AUC 0.875
- info, evidence from `info.*` rules: AUC 0.527 (hidden track ratio 0.514, pre aim ratio 0.503)

Smurf check (opt in): flagged all 12 smurf series by a median fifth match and none of 36 honest new account series.

**What remains hard:**

- **Humanized aimbot and low FOV assist.** Their aim goes through the same motor pipeline as a human (smoothing, overshoot, quantized mouse). `aim.seq` lifts humanized aimbot to about one in five matches at review, but low FOV assist almost never reaches review in a single match.
- **Wallhack, closet wallhack and radar.** The information features sit near AUC 0.5 in this simulation: honest players also aim at likely angles and at enemies they heard. These cheats are not detected here. Culling, which keeps hidden enemies off the client, is the real defense.
- **ESP.** A decoy only counts when the cheater looks at it: about one ESP player in five is flagged per match and one in twenty reaches review.
- **Triggerbot near 100 ms** overlaps the fastest honest players; with `aim.seq` two in three matches reach review.
- **Fake lag** looks like a bad connection: flagged in about 59% of matches, rarely review.
- **Honest noise.** About 4 in 100 honest player matches get some flag (mostly decoy coincidences and bracket outliers); one pro player match in 3100 reached review.
- **Simulation is not the field.** The simulator was written together with the detectors. Treat these as regression numbers and a sanity check of the evidence model, not as field accuracy. Run valkyr in log only mode on your own servers before you act on it.

## Comparison by category

Categories, not products. "Typical" describes the usual shape of a category; individual products differ.

| Criterion | Kernel client anti-cheats | Server side ML systems | League client anti-cheats | Plugin based server anti-cheats | valkyr |
|---|---|---|---|---|---|
| Cost | typically licensed per title or bundled with a platform | typically commercial service | typically free for players, paid by the league | often free or low cost | free, MIT OR Apache-2.0 |
| Open source, auditable | no | no | no | sometimes | yes, code, model, training and evaluation |
| Data collected | broad view of the machine while the game runs | gameplay telemetry | broad view of the machine during matches | gameplay events of one game | gameplay events; optional client SDK sends only the fields in [PRIVACY.md](PRIVACY.md) |
| Kernel driver, player trust | required, sometimes loaded at boot | none | sometimes required | none | none; kernel tier only through separate, opt in valkyr-guard |
| Platforms | usually Windows first | server side, any client | usually Windows | one game or server software | Windows, macOS, Linux servers; any client |
| Setup time | integration with a vendor | integration with a vendor | players install a client | install a plugin | server side in an afternoon, bridges and SDKs |
| False positive transparency | rarely published | rarely published | rarely published | varies | ROC and FP per 1000 honest matches published and reproducible |
| ML aim model | varies | yes, closed | rarely | rarely | yes, open, retrainable |
| Server authority features (culling, honeypots) | not their scope | sometimes | not their scope | sometimes | culling, sound culling, fuzzing, decoys |
| Community review | no | no | sometimes by admins | no | built in jury with juror accuracy and collusion checks |
| Webhooks and API | vendor specific | vendor specific | limited | varies | documented HTTP API, signed webhooks, SSE stream |
| Self hosting | no | usually no | no | yes | yes, single binary or container |
| Game coverage | titles that integrate it | titles that integrate it | games the league supports | one game | any game whose server can send events |

## When valkyr is not enough

> **Read this before you rely on valkyr alone.**
>
> - **DMA hardware** reads game memory from a PCIe card; nothing on the machine sees it.
> - **Hypervisor cheats** run below the operating system.
> - **External aim hardware** (input devices that emulate a mouse, video capture with computer vision) produces input that looks human to the machine.
> - **Client tampering in games without server authority.** If the client decides hits, positions or inventory and the server just believes it, no server side anti-cheat can tell truth from lies.
> - **Information cheats used with discipline** (a radar on a second screen, played with honest aim) leave almost nothing in telemetry.
>
> valkyr catches only what changes how a player plays. To raise the bar on the client, combine it with a client anti-cheat: keep valkyr as the server side authority and evidence layer, forward the client anti-cheat's findings as `client.*` hints (or `POST /v1/guard/signals`), and let the trust ledger weigh them together. Make the server authoritative first and cull what the client must not know: that removes whole classes of cheats instead of detecting them.

## Adoption path

1. **Server side in an afternoon.** Run valkyr-server, send frames and shots from your game server or a bridge, keep every action at `log` and watch the verdicts for a few days.
2. **Act on it.** Turn on kicks and temporary bans, webhooks to your moderation channel, the review jury and appeals. Add culling and decoys where your game allows it.
3. **Client tier.** Ship `valkyr-client` heartbeats in the game: they make tampering visible to the server as hints.
4. **Optional kernel tier.** For competitive queues only, offer the separate valkyr-guard kernel sensor as a player opt in, or keep the client anti-cheat you already run and feed its findings in as hints.

## Bans, appeals and community review

- **Actions:** `log`, `review`, `shadow_queue`, `kick`, `restrict` (temporary), `ban` (off unless configured). Moderators also have warnings and kicks (`POST /v1/warnings`, `POST /v1/kicks`).
- **Bans:** kinds `shadow` (the player keeps playing, matched with other suspects), `temporary` and `permanent`, with scopes `global`, `game:<id>`, `server:<id>` and `league:<id>`. Every ban stores an evidence bundle: recent flags, guard signals, replay ids, model scores and the trust report.
- **Automatic bans** from the trust policy are `temporary` by default and never `permanent` unless you set `[bans] auto = "permanent"`.
- **Ban waves:** with `wave_mode = "interval"` or `"delay"`, bans are queued and activate together (plus jitter), so cheat makers cannot tell which build was detected.
- **Appeals:** `POST /v1/bans/{id}/appeals`, then a moderator upholds, overturns (lifts the ban and clears trust) or reduces it. With `appeal_jury = true` every appeal opens a review case.
- **Community review jury:** 7 jurors per case, at least 5 votes, a 0.7 supermajority, jurors weighted by trust and past accuracy, hidden votes, collusion detection (`GET /v1/review/collusion`) and a review page at `/review`. Outcomes can become training labels.
- **Ban evasion** (opt in): account and device links stored only as salted hashes, a join check at `GET /v1/players/{id}/standing`.

More: [Bans and appeals](https://kwy404.github.io/valkyr/docs/bans-appeals.html), [Community review](https://kwy404.github.io/valkyr/docs/community-review.html).

## Server API and webhooks

Bearer keys with roles `ingest`, `read`, `review`, `moderator` and `admin` (admin can do everything); per key rate limits (429 with `Retry-After`) and `Idempotency-Key` on every POST. The full contract is [`docs/openapi.json`](docs/openapi.json) (OpenAPI 3.1), webhook bodies are described in [`docs/schemas`](docs/schemas), and the [API reference](https://kwy404.github.io/valkyr/docs/api.html) is generated from it.

| Method | Path | Role | Purpose |
|---|---|---|---|
| POST | `/v1/matches/{match_id}/events` | ingest | submit telemetry, get verdicts |
| PUT | `/v1/matches/{match_id}/world` | ingest | declare level geometry |
| POST | `/v1/matches/{match_id}/end` | ingest | end a match |
| GET | `/v1/actions` | ingest | poll the enforcement queue with a cursor |
| GET | `/v1/players/{player}/trust` | read | trust report |
| GET | `/v1/players/{player}/verdicts` | read | verdict history, newest first |
| GET | `/v1/players/{player}/evidence` | read | evidence bundle |
| POST | `/v1/players/{player}/clear` | admin | grant an appeal: clear trust and verdict history |
| POST | `/v1/sessions` | ingest | open a client heartbeat session |
| POST | `/v1/sessions/{session_id}/heartbeat` | ingest | verify a heartbeat |
| POST | `/v1/review/jurors` | admin | add or update a juror |
| POST, GET | `/v1/review/cases` | admin, review | open a case, list a juror's cases |
| GET | `/v1/review/cases/{case_id}` | review | case and evidence |
| POST | `/v1/review/cases/{case_id}/votes` | review | cast a vote |
| POST | `/v1/review/cases/{case_id}/close` | admin | close a case |
| GET | `/v1/review/collusion` | admin | juror pairs voting together against the majority |
| POST, GET | `/v1/bans` | moderator | ban a player, list bans |
| GET, DELETE | `/v1/bans/{ban_id}` | moderator | ban with evidence, unban |
| POST | `/v1/bans/{ban_id}/appeals` | moderator or ingest | file an appeal |
| GET | `/v1/appeals` | moderator | list appeals |
| POST | `/v1/appeals/{appeal_id}/decision` | moderator | uphold, overturn or reduce |
| POST | `/v1/warnings`, `/v1/kicks` | moderator | warn or kick a player |
| GET | `/v1/waves` | moderator | ban wave state |
| POST | `/v1/waves/run` | admin | run a ban wave now |
| POST | `/v1/links` | moderator or ingest | record an account link token (opt in) |
| GET | `/v1/players/{player}/links` | moderator | linked accounts |
| GET | `/v1/players/{player}/standing` | ingest or read | join check: bans in effect and evasion risk |
| POST | `/v1/guard/signals` | ingest | signed guard signals (hints) |
| GET | `/v1/stream` | read | live Server-Sent Events stream |
| GET | `/v1/audit` | admin | audit log tail |
| GET | `/v1/health` | none | health check |
| GET | `/metrics` | none or metrics token | Prometheus metrics |
| GET | `/review` | none (page; the API calls need a review key) | review jury web page |

**Webhooks.** Event types: `verdict`, `action`, `review.closed`, `kick`, `warning`, `ban.created`, `ban.activated`, `ban.updated`, `ban.revoked`, `ban.expired`, `wave.executed`, `appeal.filed`, `appeal.decided`, `guard.signal`; format `json` or `discord`. Each request carries `Valkyr-Event`, `Valkyr-Delivery` and

```text
Valkyr-Signature: t=<unix ms>,v1=<hex HMAC-SHA256(secret, "<t>.<raw body>")>
```

Failed deliveries (network errors, 5xx, 429) are retried with exponential backoff. Only `http://` receivers are delivered natively (no TLS client in the service); put a local relay or TLS reverse proxy in front of `https://` receivers. Verify the signature over the raw body and reject timestamps more than five minutes away. A complete Node.js receiver:

```js
import { createServer } from 'node:http';
import { createHmac, timingSafeEqual } from 'node:crypto';

const SECRET = process.env.VALKYR_WEBHOOK_SECRET;

function verify(header, raw, secret, now = Date.now()) {
  let t = null;
  const sigs = [];
  for (const part of header.split(',')) {
    const [k, v] = part.split('=', 2);
    if (k === 't') t = v;
    else if (k === 'v1') sigs.push(Buffer.from(v, 'hex'));
  }
  if (t === null || Math.abs(now - Number(t)) > 5 * 60 * 1000) return false;
  const want = createHmac('sha256', secret).update(`${t}.`).update(raw).digest();
  return sigs.some((s) => s.length === want.length && timingSafeEqual(s, want));
}

createServer((req, res) => {
  const chunks = [];
  req.on('data', (c) => chunks.push(c));
  req.on('end', () => {
    const raw = Buffer.concat(chunks);
    if (!verify(req.headers['valkyr-signature'] ?? '', raw, SECRET)) {
      res.writeHead(401).end();
      return;
    }
    console.log(req.headers['valkyr-event'], raw.toString().slice(0, 160));
    res.writeHead(204).end();
  });
}).listen(9000, '127.0.0.1');
```

In Rust use `valkyr_server::verify_signature`; from a shell, `valkyr verify-webhook --secret S --signature "t=..,v1=.." --body-file F`. More languages: [Webhooks](https://kwy404.github.io/valkyr/docs/webhooks.html).

## Client SDK and privacy

`valkyr-client` is the optional client half: the game creates a `ClientSession`, sends a `Hello` (random per session ed25519 key, build hash, manifest root) through its own game server, and answers each server `Challenge` with a signed `Heartbeat`. The server checks signatures, nonces, counters, key rotation, build allow list, manifest root and clock speed with `SessionVerifier`; problems and raised signals become low weight `client` evidence, never a verdict on their own. It also provides `Protected<T>` values and `Canary` decoys against memory editing.

The crate has no `unsafe` code (the few OS calls live in the audited `valkyr-sys`, which only ever looks at the current process). It never injects code, never opens or reads other processes, never installs drivers and never scans files beyond the files the game lists in its manifest. Module and overlay checks are opt in and send only hashes. The exact list of every field, what the server stores and for how long is in [PRIVACY.md](PRIVACY.md). Guide: [Client SDK](https://kwy404.github.io/valkyr/docs/client-sdk.html), example: [`crates/valkyr-client/examples/heartbeat.rs`](crates/valkyr-client/examples/heartbeat.rs).

## Installers and packages

- **Setup app** (`valkyr-setup-*`): a branded installer in user mode (no admin rights, no drivers, no services). It downloads only the components you pick (server, CLI, SDK), verifies the ed25519 signature of the release manifest with a key compiled into the binary, checks the SHA-256 of every file, and records a receipt so repair, update and uninstall touch exactly those files. Available in English, Portuguese, Spanish and Japanese.
- **Native packages:** per user MSI on Windows (`%LOCALAPPDATA%\Programs\valkyr`, `bin` added to the user PATH), `.pkg` and `.dmg` on macOS, `.deb` and `.rpm` (with a hardened systemd unit, not enabled) and AppImage on Linux.
- **Archives:** portable zip on Windows, tarballs elsewhere, each with `valkyr`, `valkyr-server`, the `valkyr-ffi` libraries in `lib/` and `valkyr.h` in `include/`.
- **Container:** `ghcr.io/kwy404/valkyr-server` for `linux/amd64` and `linux/arm64`, distroless, non root, port 7420, volume `/var/lib/valkyr`.
- **Verification:** `SHA256SUMS` over every asset, `manifest.json` and `manifest.json.sig`, and GitHub build provenance attestations (`gh attestation verify <file> --repo kwy404/valkyr`). Authenticode and Apple notarization run when the signing secrets are configured.

Asset list: [`packaging/ASSETS.md`](packaging/ASSETS.md), signing: [`packaging/SIGNING.md`](packaging/SIGNING.md).

<p align="center"><img src="docs/assets/installer/04-components.png" alt="The valkyr setup app on the component selection step" width="640"></p>

## Benchmarks

`cargo bench -p valkyr-core --bench tick`: wall time in `Engine::ingest` per player per server tick, release build, single thread, best of three 30 s runs, on an AMD Ryzen 7 7800X3D (8 cores, 16 threads), 16 GB RAM, Windows 10. Players run circles through an arena with 4 walls, 13 crates and 6 occluders, send one frame per tick and fire about once every two seconds.

| Players | 32 Hz | 64 Hz |
|---:|---:|---:|
| 10 | 4.8 us | 6.3 us |
| 32 | 13.2 us | 17.2 us |
| 64 | 33.2 us | 34.9 us |

Cost per player grows with the player count because information and aim analysis look at every enemy. A 64 player server at 64 Hz spends about 2.2 ms of one core per tick. A full simulated 120 s match with 10 players takes about 30 ms to simulate and judge.

## Compatibility

| | |
|---|---|
| Rust | MSRV 1.82 (edition 2021); CI runs stable on Linux, Windows and macOS and 1.82 on Linux |
| Server and CLI | Windows x64 and arm64, macOS Apple silicon and Intel, Linux x64 and arm64 (glibc), container for amd64 and arm64 |
| Client signals (`valkyr-sys`) | debugger check on Windows, Linux and macOS; hypervisor bit via CPUID on x86 and x86_64; hardware breakpoints on Windows x86_64; overlay windows on Windows; module list and code section on Windows and Linux; checks a platform lacks report `unsupported` |
| Engines | any engine through the C ABI or HTTP; bindings for C, C++ (Unreal), C# (Unity, .NET Framework 4.8.1 tested) and GDScript (Godot 4, untested) |
| Storage | SQLite (default), PostgreSQL, or JSON files |

## Workspace layout

| Path | Crate | What it does |
|---|---|---|
| [`crates/valkyr-core`](crates/valkyr-core) | `valkyr-core` | detection engine: events, detectors, aim models, trust ledger, policy, culling, replay, review board, account checks |
| [`crates/valkyr-client`](crates/valkyr-client) | `valkyr-client` | optional client helpers: heartbeat protocol, session, integrity manifest, protected values, tamper signals |
| [`crates/valkyr-sys`](crates/valkyr-sys) | `valkyr-sys` | the few audited OS calls of the client, current process only |
| [`crates/valkyr-ffi`](crates/valkyr-ffi) | `valkyr-ffi` | C ABI (`cdylib`, `staticlib`) and `include/valkyr.h` |
| [`crates/valkyr-server`](crates/valkyr-server/README.md) | `valkyr-server` | the service and the `valkyr` CLI: HTTP API, moderation, jury, webhooks, storage, metrics |
| [`examples/sim`](examples/sim/RESULTS.md) | `valkyr-sim` | deterministic match simulator and evaluation |
| [`tools/valkyr-train`](tools/valkyr-train/README.md) | `valkyr-train` | seeded trainer and evaluator of the sequence aim model |
| [`installer`](installer) | `valkyr-installer` | branded user mode setup app |
| [`bindings`](bindings) | | C, C++, C# and Godot bindings and examples |
| [`integrations`](integrations/README.md) | | server side bridges for existing games |
| [`packaging`](packaging) | | MSI, pkg, dmg, deb, rpm, AppImage, container and systemd files |
| [`docs`](docs) | | the website, `openapi.json`, JSON Schemas, example config and evaluation data |
| [`site`](site), [`scripts`](scripts) | | website sources and build script |
| [`guard`](guard/README.md) | | optional client tiers: tray companion app, local agent, real time client scanner, and the opt in kernel sensor (Windows KMDF, Linux eBPF) |
| [`plugins`](plugins/README.md) | | ready integrations for 46 games and engines, including GTA V roleplay (ESX, QBCore, vRP), Minecraft, survival games and leagues |
| [`dashboard`](dashboard/README.md) | | operator admin panel with a demo mode that needs no server |

## FAQ

**Does valkyr need a kernel driver or admin rights?**
No. valkyr core, server, client SDK and installer run in user mode. The only kernel component is in the separate, opt in valkyr-guard project.

**Can cheaters bypass the client SDK?**
Yes, and that is expected. Anything on the player's machine can be changed by its owner. The client tier only raises the cost of casual cheats and adds hints; the server decides from what it observes.

**Will it ban my players automatically?**
Not permanently. Out of the box the strongest automatic action is a temporary restriction, enforcing actions need two independent rules, and you can keep everything at `log` or `review` while you build confidence.

**Does it catch wallhacks?**
Mostly not by statistics, as the evaluation shows. The effective defense is server side culling, so the client never receives what the player cannot see, plus decoys for ESP.

**How accurate is it?**
See [Evaluation](#evaluation): published per cheat detection rates and false positives per 1000 honest player matches from a reproducible simulation, with its limits stated.

**Which engines and games are supported?**
Any game whose server can send events: Rust in process, C, C++ and C# through the C ABI, everything else through HTTP. See [Engines and integrations](#engines-and-integrations).

**What data does it collect about players?**
Gameplay events your server already has, and, only if you ship the client SDK, the fields listed in [PRIVACY.md](PRIVACY.md).

**Can I self host it? Is there a hosted service?**
You self host it: one binary or one container, with SQLite by default. There is no hosted service.

**Does it replace my client anti-cheat?**
It complements it. See [When valkyr is not enough](#when-valkyr-is-not-enough).

## Website

The website is built with [Monsoon](https://github.com/kwy404/monsoon), [Voodoo.js](https://github.com/kwy404/Voodoo.js) and [glyphfox](https://github.com/kwy404/glyphfox). Sources are in [`site/`](site), the generator is [`scripts/build-site.mjs`](scripts/build-site.mjs), and the output is served from [`docs/`](docs).

## Contributing and security

See [CONTRIBUTING.md](CONTRIBUTING.md) and [CHANGELOG.md](CHANGELOG.md). Report vulnerabilities privately as described in [SECURITY.md](SECURITY.md).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option. Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.

Copyright 2026 Alexandre Kohler.

## Trademarks

Game, engine and platform names belong to their respective owners and are used only to describe compatibility. valkyr is not affiliated with, endorsed by or sponsored by any of them.
