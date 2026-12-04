# valkyr threat model

This document says what valkyr defends, against whom, with which layer, and where it stops. It is written for game operators who decide how much to rely on it and for players who want to know what runs on their machine. A cheat author learns nothing here that they do not already know; an operator who believes an anti-cheat is stronger than it is makes worse decisions.

The numbers below come from the reproducible simulation in [`examples/sim/RESULTS.md`](examples/sim/RESULTS.md) and [`docs/data/eval.json`](docs/data/eval.json) (base seed 20261204, 300 mixed and 100 honest only matches of 120 s, 3100 honest player matches), and from the held out evaluation of the sequence aim model in [`docs/data/ml-eval.json`](docs/data/ml-eval.json). They are regression numbers from a simulator written together with the detectors, not field accuracy.

## Core assumption

**Anything that runs on the player's machine can be read, changed or replaced by its owner.** A kernel driver raises the cost of that; it does not remove it. valkyr therefore treats the game server as the only authority and everything that comes from a client as a claim or a hint.

## Assets

| Asset | Why it matters |
|---|---|
| Fair matches | The thing players come for. Cheats that change outcomes are the main harm. |
| Information the server holds | Positions of hidden enemies, items, economy state. Leaked information enables wallhacks, radar and ESP. |
| Game economy and items | Duplication and impossible gains break trading and progression. |
| Player standing | A wrong ban harms an honest player; bans must be explainable and appealable. |
| Player privacy | Players should not trade their privacy for fair play. |
| The valkyr deployment | API keys, webhook secrets, link salts, the trust ledger, ban records and the audit log. |
| Release integrity | Binaries and installers players and operators download. |

## Attackers

| Attacker | Capability | Goal |
|---|---|---|
| Casual cheater | runs a public cheat or a memory editor | win more, skip progression |
| Paid cheat user | runs a private, maintained cheat; may pay for humanized aim or external hardware | win while avoiding detection |
| Cheat developer | reverse engineers the game and the anti-cheat, controls the client completely | sell a cheat that survives |
| Hardware cheater | DMA card, second machine with video capture and computer vision, input device that emulates a mouse | avoid every on machine check |
| Economy exploiter | finds server bugs, replays or forges requests | duplicate items or currency |
| Smurf or ban evader | creates new accounts | play against weaker players, return after a ban |
| Abusive insider or juror | holds a key or a juror seat | ban rivals, protect friends |
| Network attacker | sees or modifies traffic between game server, valkyr and webhook receivers | forge events or webhooks |

## The three tiers

| Tier | Where | Required | Decides | Contents |
|---|---|---|---|---|
| Server | game server and valkyr | yes | yes, the only tier that can act | `valkyr-core` detectors, trust ledger, policy, culling and decoys; `valkyr-server` API, moderation, jury, webhooks |
| Client | game process, user mode | no | no, hints only | `valkyr-client`: signed heartbeats, integrity manifest, protected values, tamper signals |
| Kernel | player's OS kernel | no, player opt in | no, hints only | not in this repository: the separate valkyr-guard project (Windows KMDF driver, Linux eBPF sensor, macOS design) or a third party client anti-cheat |

valkyr itself (core, server, client SDK, installer) runs in user mode only and never requires a driver.

## What each tier stops

### Server tier

Stops or detects whatever changes what the server observes:

| Cheat | How | Simulation result (detection at review or stronger, median time) |
|---|---|---|
| Speed hack | speed over a window, clock drift (`movement.speed`, `network.timescale`) | 100%, 17.0 s |
| Fly | airtime against gravity (`movement.fly`, `movement.jump`) | 100%, 22.4 s |
| Teleport | position jumps without a spawn (`movement.teleport`) | 100%, 35.1 s |
| Bunny hop script | jump timing (`movement.bhop`) | 96.4%, 40.4 s |
| Replayed frames | sequence numbers and clocks (`network.replay`) | 100%, 20.1 s |
| Rapid fire | weapon table (`combat.fire_rate`) | 85.7%, 33.9 s |
| Item duplication | item ledger (`economy.dupe`) | 100%, 25.3 s |
| Blatant aimbot | snaps, aim model, sequence model | 100%, 19.4 s |
| Triggerbot | shot delay, sequence model | 66.7%, 51.5 s |
| Humanized aimbot | sequence model over many engagements | 21.1%, 68.4 s |
| Low FOV aim assist | sequence model | 1.8%, 70.9 s |
| Fake lag | burst timing (`network.fake_lag`) | 5.4%, 72.9 s |
| ESP that draws everything | honeypot decoys (`info.decoy`) | 3.6%, 58.4 s |
| Wallhack | hidden tracking and pre aim statistics | 0.0% |
| Closet wallhack | same | 0.0% |
| Radar | paths toward hidden enemies | 0.0% |

It also prevents rather than detects:

- **Server authority.** If the server simulates movement, validates hits with lag compensation and owns the economy, most client lies are simply rejected.
- **Culling.** `valkyr_core::visibility` decides what each client could see or hear; the server never sends the rest. A wallhack cannot draw an enemy the client never received. This is the strongest defense against wallhacks, radar and ESP, and it is why the weak statistical numbers above matter less in a game that culls.
- **Decoys.** Fake entities sent to one player at a time; looking at one is strong evidence (`info.decoy`, weight 3.5).

### Client tier (`valkyr-client`)

Raises the cost of casual cheats and makes some tampering visible:

- Signed heartbeats with per session ed25519 keys, server nonces, strictly increasing counters and key rotation: a client that stops reporting, replays or forges heartbeats shows up as protocol problems.
- Build hash and manifest root of the game's own listed files: a modified game build or changed data files are visible.
- Code section hash and drift, debugger attached, hardware breakpoints, timing anomalies, `LD_PRELOAD` or `DYLD_INSERT_LIBRARIES`, clock jumps and clock speed against the server.
- Opt in: hashes of unexpected module file names and of overlay window titles (salted per session).
- `Protected<T>` values and `Canary` decoys against memory editors.

What it does not do: it cannot prove that a modified client reports the truth. A cheat inside the game process can patch the collector, sign its own heartbeats with the session key and report `clear`. Every client signal is therefore a hint: `client.signal` weighs 0.4 log odds, `client.problem` 1.0, and a verdict built only from client evidence is capped at `review`.

### Kernel tier (separate valkyr-guard component)

Optional and off by default; the player opts in from a consent screen and the sensor runs only while a protected game runs. According to the valkyr-guard documentation it strips memory access rights from other processes on Windows, reports remote threads and risky driver loads, and on Linux uses an eBPF LSM hook on `ptrace_access_check`. It sees public user mode tools, injected modules and external memory readers that use the OS. Its findings reach valkyr-server as signed `client.guard.*` signals with weights between 0.3 and 1.0 and stay hints unless the operator lists a type in `[guard] strong`. A kernel cheat loaded before the sensor, or through a signed vulnerable driver, runs at the same privilege and can blind it.

## What no system can stop

These attacks never touch anything an anti-cheat on the machine can observe, or they exploit a game design that trusts the client. No client, kernel or server product removes them; only server side analysis of play can notice some of them, and only when they change how the player plays.

| Attack | Why it is out of reach | What valkyr can still do |
|---|---|---|
| DMA hardware (PCIe card reading memory) | reads RAM without the CPU or OS seeing it | judge behavior: aim and information use |
| Hypervisor cheats | run below the operating system and hide from it | judge behavior; the client hypervisor bit is a hint only and never treated as cheating |
| External aim hardware (mouse emulating devices, capture card with computer vision on a second machine) | input looks like a human device | the aim models look at the shape of aim; well humanized hardware aim stays close to the honest distribution |
| Client tampering in games without server authority | the server believes what the client says | state checks (`state.mismatch`, `state.bounds`) where the server has the truth; otherwise make the server authoritative first |
| Information cheats used with discipline | a radar on a second screen with honest aim leaves almost nothing in telemetry | culling removes most of the information; decoys catch careless use |

## Attacks on valkyr itself

| Attack | Defense |
|---|---|
| Forged telemetry from a client | Only the game server holds an `ingest` key; clients never call valkyr-server directly. Keys are stored as SHA-256 hashes in the database. |
| Stolen API key | Roles limit what a key can do; per key rate limits; every enforcement and moderation action is in the append only audit log with the key name. Rotate keys with `valkyr init --force` or the database. |
| Forged or replayed heartbeats | ed25519 signatures over a canonical encoding, single use nonces with a TTL, counters, mandatory rotation if configured. |
| Forged guard signals | Ed25519 envelopes verified against pinned `[[guard.keys]]`, clock skew limit, increasing `seq`. |
| Forged webhooks | HMAC-SHA256 over the timestamp and raw body, five minute tolerance on the receiver. |
| Network attacker | The service speaks plain HTTP by design (no TLS stack inside): keep it on localhost or a private network and put a TLS reverse proxy in front of anything that crosses the internet. The PostgreSQL client has no TLS either: use a private network or a tunnel. |
| Request floods | Body and batch size limits, per key token bucket rate limits, bounded queues and buffers. |
| Jury collusion or abuse | Hidden votes, pseudo random juror assignment, juror weighting by accuracy, a minimum accuracy, collusion detection, and moderators who decide appeals. |
| Detection timing analysis by cheat makers | Ban waves delay and batch bans so a cheat maker cannot tell which build was detected. |
| Tampered release downloads | SHA256SUMS, build provenance attestations, and an ed25519 signed installer manifest checked by the setup app. |

## False positives

The policy is designed so that one detector never removes an honest player:

- Kick and stronger actions need evidence from at least two independent rules or groups.
- Evidence of one rule saturates at three times its weight; correlated learned aim signals count as one source capped at 4.5 log odds.
- Evidence decays with a 30 minute half life.
- Permanent bans are off unless the operator configures them; automatic bans from the server are temporary by default.
- Every verdict is explainable and every ban can be appealed.

Measured on 3100 honest player matches in the simulation: 0.3 per 1000 reached review or stronger (one pro player match, on accumulated `info.decoy` and `combat.hit_invalid` evidence, no aim signal), and 39.7 per 1000 had any flag at all, mostly decoy coincidences and skill bracket outliers. On the trainer's held out split, 0 of 1408 honest player matches crossed the `aim.seq` threshold (upper 95% bound 1.92 per 1000).

## Residual risks

| Risk | Size today | Mitigation |
|---|---|---|
| Humanized aimbot | 21.1% reach review in a match; `aim.seq` fires on 38.6% | evidence accumulates across matches for a persistent account; review jury |
| Low FOV aim assist | 1.8% reach review; `aim.seq` fires on 14.0% | several matches per account; richer input data |
| Wallhack, closet wallhack, radar | 0% reach review; info family AUC 0.527 | culling; decoys |
| ESP | 3.6% reach review; 28.6% flagged | decoys over many matches |
| Fake lag | 5.4% reach review; 58.9% flagged | server side lag compensation limits |
| Honest player flagged | 39.7 per 1000 any flag, 0.3 per 1000 at review | two rule rule, decay, review, appeals |
| Simulation gap | unknown in the field | run in log only mode first; publish your own numbers |
| Client tier bypass | expected | it only produces hints |
| Kernel tier bypass (valkyr-guard) | expected for kernel and hypervisor cheats | it only produces hints |

## Out of scope

- Hiding, obfuscating or virtualizing the anti-cheat.
- Scanning the player's files, other processes, screens, key presses or browser data.
- Anything that runs when no protected game runs.
- Interacting with, replacing or working around any game's own anti-cheat.

See also [PRIVACY.md](PRIVACY.md), [SECURITY.md](SECURITY.md) and the website pages [Threat model](https://kwy404.github.io/valkyr/docs/threat-model.html) and [Protection tiers](https://kwy404.github.io/valkyr/docs/protection-tiers.html).
