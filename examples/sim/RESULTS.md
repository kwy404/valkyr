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
  nearest enemy through walls), closet wallhack (mostly plays like its
  archetype, only now and then pre-aims or briefly tracks a hidden enemy
  within 40 m), radar (paths toward enemies), ESP that draws
  every entity including decoys, speedhack 1.2 to 1.5x, fly, teleport, bhop
  script, fake lag, replayed frames, fire rate, item dupe, smurf.

<!-- generated:start -->
Command: `cargo run -p valkyr-sim --release -- eval`

Machine: AMD Ryzen 7 7800X3D (8 cores, 16 threads), 16 GB RAM, Windows 10, release build, 8 worker threads. Runtime: 59.2 s. Base seed: 20261204. Matches last 120 s at 32 Hz with 10 players.

Runs: 40 honest warm up matches for the population baselines, 300 mixed matches (7 honest players and 3 cheaters each, cheats and archetypes cycled), 100 honest only matches, 12 smurf series of 8 matches. Mixed match m uses seed mix(20261204, 0x10000000 + m), honest match m mix(20261204, 0x20000000 + m), warm up mix(mix(20261204, 0x30000000), 0xB00 + m).

### Detection per cheat

Detection means the trust ledger reached Review or a stronger action. TTD is measured from the moment the cheat was switched on.

| cheat | player matches | detection (Review+) | any flag | aim.seq fired | median TTD s | main rules |
|---|---:|---:|---:|---:|---:|---|
| blatant_aimbot | 57 | 100.0% | 100.0% | 100.0% | 19.4 | aim.seq (905), aim.snap (598), aim.model (489) |
| humanized_aimbot | 57 | 21.1% | 45.6% | 38.6% | 68.4 | aim.seq (98), stats.outlier (3), info.decoy (2) |
| low_fov_assist | 57 | 1.8% | 21.1% | 14.0% | 70.9 | aim.seq (22), stats.outlier (3), info.decoy (2) |
| triggerbot | 57 | 66.7% | 89.5% | 86.0% | 51.5 | aim.seq (269), aim.trigger (46), stats.outlier (3) |
| wallhack | 56 | 0.0% | 5.4% | 0.0% | - | info.decoy (2), stats.outlier (1) |
| closet_wallhack | 56 | 0.0% | 3.6% | 0.0% | - | info.decoy (2) |
| radar | 56 | 0.0% | 0.0% | 0.0% | - |  |
| esp_decoy | 56 | 3.6% | 28.6% | 0.0% | 58.4 | info.decoy (16), stats.outlier (3) |
| speedhack | 56 | 100.0% | 100.0% | 0.0% | 17.0 | network.timescale (735), info.decoy (3), combat.hit_invalid (1) |
| fly | 56 | 100.0% | 100.0% | 0.0% | 22.4 | movement.jump (480), movement.fly (455), movement.ground_spoof (276) |
| teleport | 56 | 100.0% | 100.0% | 0.0% | 35.1 | movement.teleport (429), info.decoy (1), stats.outlier (1) |
| bhop_script | 56 | 96.4% | 100.0% | 0.0% | 40.4 | movement.bhop (427), info.decoy (1), stats.outlier (1) |
| fake_lag | 56 | 5.4% | 58.9% | 0.0% | 72.9 | network.fake_lag (36), combat.hit_invalid (28), info.decoy (1) |
| replay | 56 | 100.0% | 100.0% | 0.0% | 20.1 | network.replay (1038), network.clock_regress (28), movement.teleport (9) |
| fire_rate | 56 | 85.7% | 100.0% | 0.0% | 33.9 | combat.fire_rate (424), info.decoy (4), stats.outlier (1) |
| dupe | 56 | 100.0% | 100.0% | 0.0% | 25.3 | economy.dupe (333), info.decoy (1), stats.outlier (1) |

### Honest players

Mixed and honest only matches together.

| archetype | player matches | Review FP / 1000 | any flag / 1000 | rules that fired |
|---|---:|---:|---:|---|
| casual | 517 | 0.0 | 21.3 | info.decoy (11) |
| average | 517 | 0.0 | 40.6 | info.decoy (10), stats.outlier (11) |
| skilled | 517 | 0.0 | 30.9 | economy.dupe (1), info.decoy (12), stats.outlier (3) |
| pro | 517 | 1.9 | 50.3 | combat.hit_invalid (1), info.decoy (18), stats.outlier (8) |
| bad_connection | 516 | 0.0 | 52.3 | combat.fire_rate (1), combat.hit_invalid (2), combat.silent_aim (1), info.decoy (8), stats.outlier (15) |
| scroll_hopper | 516 | 0.0 | 42.6 | economy.dupe (1), info.decoy (12), stats.outlier (9) |
| all | 3100 | 0.3 | 39.7 | combat.fire_rate (1), combat.hit_invalid (3), combat.silent_aim (1), economy.dupe (2), info.decoy (71), stats.outlier (46) |

### Smurf (opt in, `accounts.smurf = true`)

| group | series | flagged | median match of first flag |
|---|---:|---:|---:|
| smurf (pro on a new account) | 12 | 100.0% | 5 |
| honest new accounts | 36 | 0.0% | - |

### Population baselines

5 brackets after warm up. `stats.outlier` fired 32 times on 32 honest player matches and 75 times on 75 cheater player matches.

### ROC per detector family

Positives are cheaters of the family, negatives every honest player. Scores are per player match.

| family | score | AUC | positives | negatives |
|---|---|---:|---:|---:|
| aim | aim model probability (end of match) | 0.885 | 228 | 3100 |
| aim | evidence from aim.* rules (llr) | 0.800 | 228 | 3100 |
| aim | sequence model aggregate (largest over checkpoints) | 0.998 | 228 | 3100 |
| info | evidence from info.* rules (llr) | 0.527 | 224 | 3100 |
| info | hidden_track_ratio feature | 0.514 | 224 | 3100 |
| info | preaim_ratio feature | 0.503 | 224 | 3100 |
| movement | evidence from movement.* rules (llr) | 0.875 | 224 | 3100 |
| network | evidence from network.* rules (llr) | 0.908 | 168 | 3100 |

### Sequence aim model (`aim.seq`)

`crates/valkyr-core/models/aim-seq.json`, aim-seq v1, a 1D temporal convolution network with 3841 parameters over 15 input channels per tick, scored on windows of 64 ticks before and 16 after each shot or target acquisition. Window scores are Platt calibrated, the mean of the top 100% of a player's calibrated window log odds is the match aggregate, and `aim.seq` fires when it reaches 1.77 after at least 10 windows. Trained by `cargo run -p valkyr-train --release` on its own seeds (see `tools/valkyr-train/README.md`); on the trainer's held out split the window AUC is 0.959 and the player match AUC 0.8582, with 0 of 1408 honest player matches over the threshold (full tables in `docs/data/ml-eval.json`). The `aim.seq fired` column above is measured in this evaluation, on seeds the model never saw.

Learned and statistical aim signals (`aim.model`, `aim.seq`, `stats.outlier`, `aim.outlier`, `aim.reaction`) form the `aim_learned` evidence group: the strongest plus half of the others, capped at 4.5 log odds, counted as one source for enforcement. `mean_log_odds_by_source` in `docs/data/eval.json` lists what every source contributed at match end.

### Aim model

`crates/valkyr-core/models/aim.json`, aim v1, logistic regression on standardized features.

Trained on 120 aim cheaters and 1120 honest players, tested on 120 and 1120 from disjoint seeds (train mix(20261204, 0x70000000 + m) for m < 160, test mix(20261204, 0x80000000 + m) for m < 160). Test AUC 0.874 (train 0.876); boosted stumps (60 rounds) reach 0.885 on the same split. The bias was shifted by 0.35 logits so the most aim-like honest training player sits two logits under the engine threshold 0.97; on the test set 29 aim cheaters and 0 honest players end the match above it.

| feature | importance | weight |
|---|---:|---:|
| reaction_ms | 1.407 | -1.407 |
| fitts_r2 | 0.576 | -0.576 |
| vel_cv | 0.493 | -0.493 |
| submovements | 0.423 | +0.423 |
| accuracy | 0.267 | +0.267 |
| offgrid_ratio | 0.202 | +0.202 |
| overshoot_ratio | 0.172 | -0.172 |
| time_to_target_ms | 0.160 | +0.160 |
| trigger_delay_ms | 0.151 | +0.151 |
| fitts_slope | 0.094 | +0.094 |
| headshot_ratio | 0.074 | +0.074 |
| snap_rate | 0.047 | +0.047 |
| flick_ratio | 0.030 | +0.030 |
| switch_ms | 0.002 | +0.002 |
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

* Humanized aimbot and low FOV assist: their aim passes through the same
  motor pipeline as a human (smoothing, overshoot, quantized mouse), so per
  match features overlap with skilled players and the per match rules
  rarely fire. The sequence model (`aim.seq`), which looks at the tick by
  tick shape of each engagement, fires on about two in five humanized
  aimbot matches and one in seven low FOV matches without firing on any
  honest player, and lifts humanized aimbot from no Review to about one in
  five. Low FOV assist still almost never reaches Review in one match; it
  needs several matches per account or richer input data.
* Wallhack, closet wallhack and radar: the information features (hidden tracking against a
  time shifted phantom, pre aim on appearance, path toward hidden enemies)
  have AUC close to 0.5 in this simulation. Honest players already aim at
  likely angles and at enemies they heard, and the bots use that knowledge
  only part of the time. These cheats are not detected here.
* ESP with decoys: a decoy is only evidence when the cheater looks at it.
  About one ESP player in five is flagged per match and one in twenty
  reaches Review; honest players hit a decoy by chance at about 2 per 100
  matches. Evidence accumulates across matches for a persistent account.
* Triggerbot: with a delay near 100 ms it overlaps the fastest honest
  players (some honest match medians are under 100 ms). `aim.trigger`
  alone rarely reaches Review; with `aim.seq` (shot timing against the
  crosshair error is one of its channels) two in three matches do.
* Fake lag: held packets look like a bad connection; flagged in two thirds
  of matches, rarely Review.
* Honest any-flag rate is about 4 per 100 player matches, mostly
  info.decoy coincidences and stats.outlier on players far from their
  bracket. One honest pro player match in 3100 reached Review on
  accumulated info.decoy and combat.hit_invalid evidence (no aim signal
  fired for it); the evaluation before the closet wallhack was added had
  none, so the decoy rule is close to its limit for very accurate players. Bad connections produce the rare
  combat.through_wall and combat.hit_invalid flags.
* The smurf rule needs the opt in `accounts.smurf` and several matches; it
  flags the pro on a fresh account around its fifth match and no honest new
  account. Its evidence weight is low by design (0.5), so it never reaches
  Review alone.
* All numbers come from a simulation written together with the detectors.
  Real players and real cheats will differ; treat these as regression
  numbers and a sanity check of the evidence model, not as field accuracy.
