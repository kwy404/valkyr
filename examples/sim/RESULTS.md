# valkyr-sim results

Everything below the title is reproducible: the simulator is deterministic
(seeded xoshiro256** generator, no external randomness, results collected in
a fixed order even when matches run on several threads). The block between
the `generated` markers is rewritten by `cargo run -p valkyr-sim --release --
eval`; the rest is written by hand.

## What is simulated

* Arena: 64 x 64 m, point symmetric, outer walls, a central pillar, walls,
  tall and low (1 m) crates as colliders, hedges as sight-only occluders,
  1 m navigation grid with string pulled paths.
* Physics: run speed up to 7 m/s, gravity 20 m/s2, jump height 1.2 m, server
  tick 32 Hz, frames and shots from every player each tick.
* Human aim: log normal reactions, Fitts law minimum jerk submovements that
  overlap, overshoot and corrections, tremor, mouse quantization (yaw and
  pitch move in multiples of the sensitivity step), crosshair placement and
  recoil control that grow with skill.
* One automatic weapon (100 ms between shots; the fire rate cheat uses 55
  to 70 ms) with standing, moving and airborne spread and recoil that skill
  partly compensates; hits are decided by a ray against head, body and limb
  boxes of what the shooter's client shows.
* Network: one way latency 10 to 45 ms (good) or 80 to 150 ms (bad), jitter,
  loss with resend, lag spikes; the shooter sees enemies at their past
  position (own latency, 50 ms interpolation, enemy uplink).
* Server events: frames, shots with claimed targets, spawns, footstep and
  gunshot sounds, item transfers, profiles (rating, mouse step, matches
  played), honeypot decoys sent to one player at a time, match end.
* Honest archetypes: casual, average, skilled, pro, bad connection,
  scroll wheel hopper (honest bhop by spamming jump).
* Cheats: blatant aimbot, humanized aimbot (smoothed, fake overshoot),
  low FOV assist, triggerbot (delay about 40% of the player's own, near
  100 ms), wallhack (follows the
  nearest enemy through walls), radar (paths toward enemies), ESP that draws
  every entity including decoys, speedhack 1.2 to 1.5x, fly, teleport, bhop
  script, fake lag, replayed frames, fire rate, item dupe, smurf.

<!-- generated:start -->
Command: `cargo run -p valkyr-sim --release -- eval`

Machine: AMD Ryzen 7 7800X3D (8 cores, 16 threads), 16 GB RAM, Windows 10, release build, 8 worker threads. Runtime: 43.2 s. Base seed: 20261204. Matches last 120 s at 32 Hz with 10 players.

Runs: 40 honest warm up matches for the population baselines, 300 mixed matches (7 honest players and 3 cheaters each, cheats and archetypes cycled), 100 honest only matches, 12 smurf series of 8 matches. Mixed match m uses seed mix(20261204, 0x10000000 + m), honest match m mix(20261204, 0x20000000 + m), warm up mix(mix(20261204, 0x30000000), 0xB00 + m).

### Detection per cheat

Detection means the trust ledger reached Review or a stronger action. TTD is measured from the moment the cheat was switched on.

| cheat | player matches | detection (Review+) | any flag | median TTD s | main rules |
|---|---:|---:|---:|---:|---|
| blatant_aimbot | 60 | 100.0% | 100.0% | 30.3 | aim.snap (601), aim.model (408), stats.outlier (60) |
| humanized_aimbot | 60 | 0.0% | 16.7% | - | stats.outlier (9), info.decoy (1) |
| low_fov_assist | 60 | 0.0% | 5.0% | - | info.decoy (2), stats.outlier (1) |
| triggerbot | 60 | 3.3% | 60.0% | 75.7 | aim.trigger (46), stats.outlier (4), info.decoy (2) |
| wallhack | 60 | 0.0% | 5.0% | - | info.decoy (2), stats.outlier (1) |
| radar | 60 | 0.0% | 3.3% | - | info.decoy (1), stats.outlier (1) |
| esp_decoy | 60 | 5.0% | 21.7% | 84.6 | info.decoy (14), combat.hit_invalid (1), stats.outlier (1) |
| speedhack | 60 | 100.0% | 100.0% | 15.1 | network.timescale (852), info.decoy (2), stats.outlier (2) |
| fly | 60 | 100.0% | 100.0% | 25.4 | movement.jump (502), movement.fly (476), movement.ground_spoof (237) |
| teleport | 60 | 100.0% | 100.0% | 32.5 | movement.teleport (465), stats.outlier (1) |
| bhop_script | 60 | 93.3% | 100.0% | 49.1 | movement.bhop (381), stats.outlier (2), info.decoy (1) |
| fake_lag | 60 | 8.3% | 66.7% | 75.6 | network.fake_lag (37), combat.hit_invalid (27), info.decoy (2) |
| replay | 60 | 100.0% | 100.0% | 20.8 | network.replay (1100), network.clock_regress (31), movement.teleport (14) |
| fire_rate | 60 | 100.0% | 100.0% | 24.6 | combat.fire_rate (643), info.decoy (1) |
| dupe | 60 | 100.0% | 100.0% | 23.9 | economy.dupe (359), stats.outlier (2), info.decoy (1) |

### Honest players

Mixed and honest only matches together.

| archetype | player matches | Review FP / 1000 | any flag / 1000 | rules that fired |
|---|---:|---:|---:|---|
| casual | 517 | 0.0 | 21.3 | info.decoy (11) |
| average | 517 | 0.0 | 50.3 | combat.hit_invalid (1), info.decoy (11), stats.outlier (15) |
| skilled | 517 | 0.0 | 29.0 | combat.hit_invalid (1), economy.dupe (1), info.decoy (8), stats.outlier (5) |
| pro | 517 | 0.0 | 40.6 | combat.hit_invalid (1), info.decoy (15), stats.outlier (5) |
| bad_connection | 516 | 0.0 | 56.2 | combat.hit_invalid (3), combat.through_wall (4), info.decoy (10), stats.outlier (14) |
| scroll_hopper | 516 | 0.0 | 38.8 | info.decoy (14), stats.outlier (6) |
| all | 3100 | 0.0 | 39.4 | combat.hit_invalid (6), combat.through_wall (4), economy.dupe (1), info.decoy (69), stats.outlier (45) |

### Smurf (opt in, `accounts.smurf = true`)

| group | series | flagged | median match of first flag |
|---|---:|---:|---:|
| smurf (pro on a new account) | 12 | 100.0% | 5 |
| honest new accounts | 36 | 0.0% | - |

### Population baselines

5 brackets after warm up. `stats.outlier` fired 31 times on 31 honest player matches and 84 times on 84 cheater player matches.

### ROC per detector family

Positives are cheaters of the family, negatives every honest player. Scores are per player match.

| family | score | AUC | positives | negatives |
|---|---|---:|---:|---:|
| aim | aim model probability (end of match) | 0.897 | 240 | 3100 |
| aim | evidence from aim.* rules (llr) | 0.694 | 240 | 3100 |
| info | evidence from info.* rules (llr) | 0.528 | 180 | 3100 |
| info | hidden_track_ratio feature | 0.523 | 180 | 3100 |
| info | preaim_ratio feature | 0.536 | 180 | 3100 |
| movement | evidence from movement.* rules (llr) | 0.875 | 240 | 3100 |
| network | evidence from network.* rules (llr) | 0.908 | 180 | 3100 |

### Aim model

`crates/valkyr-core/models/aim.json`, aim v1, logistic regression on standardized features.

Trained on 128 aim cheaters and 1120 honest players, tested on 128 and 1120 from disjoint seeds (train mix(20261204, 0x70000000 + m) for m < 160, test mix(20261204, 0x80000000 + m) for m < 160). Test AUC 0.892 (train 0.922); boosted stumps (60 rounds) reach 0.906 on the same split. The bias was shifted by 2.69 logits so the most aim-like honest training player sits two logits under the engine threshold 0.97; on the test set 30 aim cheaters and 1 honest players end the match above it.

| feature | importance | weight |
|---|---:|---:|
| reaction_ms | 1.998 | -1.998 |
| fitts_r2 | 0.716 | -0.716 |
| submovements | 0.542 | +0.542 |
| fitts_slope | 0.494 | +0.494 |
| vel_cv | 0.473 | -0.473 |
| flick_ratio | 0.442 | +0.442 |
| overshoot_ratio | 0.408 | -0.408 |
| time_to_target_ms | 0.272 | +0.272 |
| offgrid_ratio | 0.086 | +0.086 |
| switch_ms | 0.080 | -0.080 |
| trigger_delay_ms | 0.066 | +0.066 |
| snap_rate | 0.033 | +0.033 |
| headshot_ratio | 0.019 | -0.019 |
| accuracy | 0.004 | -0.004 |
<!-- generated:end -->

## Benchmark

`cargo bench -p valkyr-core --bench tick` (release, single thread, same
machine as above). Players run circles through an arena with 4 walls, 13
crates and 6 occluders, send one frame per tick and fire about once every
two seconds (half hits). Figures are wall time in `Engine::ingest` per
player per tick, best of three 30 s runs.

| players | 32 Hz | 64 Hz |
|---:|---:|---:|
| 10 | 4.8 us | 6.3 us |
| 32 | 13.2 us | 17.2 us |
| 64 | 33.2 us | 34.9 us |

Cost per player grows with the number of players because information and
aim analysis look at every enemy (sight lines against the world). A 64
player server at 64 Hz spends about 2.2 ms of one core per tick.

A full simulated match (120 s, 10 players) takes about 30 ms to simulate and
judge in release.

## What remains hard

* Humanized aimbot and low FOV assist: never reached Review. Their aim
  passes through the same motor pipeline as a human (smoothing, overshoot,
  quantized mouse), so per match features overlap with skilled players. The
  aim model ranks them above honest players (fitts_r2 is the clearest
  signal), but at a threshold that keeps honest players clean most of them
  stay below it. Catching them needs longer histories (several matches per
  account) or richer input data than server frames.
* Wallhack and radar: the information features (hidden tracking against a
  time shifted phantom, pre aim on appearance, path toward hidden enemies)
  have AUC close to 0.5 in this simulation. Honest players already aim at
  likely angles and at enemies they heard, and the bots use that knowledge
  only part of the time. These cheats are not detected here.
* ESP with decoys: a decoy is only evidence when the cheater looks at it.
  About one ESP player in five is flagged per match and one in twenty
  reaches Review; honest players hit a decoy by chance at about 2 per 100
  matches. Evidence accumulates across matches for a persistent account.
* Triggerbot: with a delay near 100 ms it overlaps the fastest honest
  players (some honest match medians are under 100 ms). Flagged in 60% of
  matches, rarely reaches Review in one match.
* Fake lag: held packets look like a bad connection; flagged in two thirds
  of matches, rarely Review.
* Honest any-flag rate is about 4 per 100 player matches, mostly
  info.decoy coincidences and stats.outlier on players far from their
  bracket; none of them reached Review. Bad connections produce the rare
  combat.through_wall and combat.hit_invalid flags.
* The smurf rule needs the opt in `accounts.smurf` and several matches; it
  flags the pro on a fresh account around its fifth match and no honest new
  account. Its evidence weight is low by design (0.5), so it never reaches
  Review alone.
* All numbers come from a simulation written together with the detectors.
  Real players and real cheats will differ; treat these as regression
  numbers and a sanity check of the evidence model, not as field accuracy.
