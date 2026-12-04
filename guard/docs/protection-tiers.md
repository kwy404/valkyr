# Protection tiers

valkyr protects a game in up to three layers. The operator of the game
servers chooses, per game, which layers are expected. The player chooses
whether the kernel layer may run on their machine.

| Tier | Where it runs | Default | Crates |
|---|---|---|---|
| 1 | game server | always on | `valkyr-core`, `valkyr-server` (in the main repository) |
| 2 | game process, user mode | on when the game ships the client | `valkyr-client` (main repository), `valkyr-scan` |
| 3 | operating system kernel | off, player opt in | `valkyr-guard-kmdf`, `valkyr-guard-ebpf`, `valkyr-agent`, `valkyr-sensor-proto` |

Shared by all tiers: `valkyr-tiers` (policy, consent, admission, statement,
gate), `valkyr-ipc` (agent to companion app channel) and `valkyr-tray`
(the companion app).

## Tier 1: server side

Tier 1 is never optional and is the only tier that decides anything.

| Concern | Where |
|---|---|
| Detection on telemetry (aim, movement, economy, timing) | `valkyr-core` detectors |
| Explainable flags with rule id, severity and evidence | `valkyr-core` `Flag` |
| Trust ledger and review jury | `valkyr-server` |
| Heartbeat and session verification of tier 2 | `valkyr-core` heartbeat verifier |
| Finding stream verification of tier 2 | `valkyr_scan::StreamVerifier` (runs on the server) |
| Kernel summary verification of tier 3 | `valkyr_tiers::statement` and `valkyr_sensor_proto` batch checks |
| Admission against the game policy | `valkyr_tiers::gate::TierGate` |

Tiers 2 and 3 only produce hints. Every client signal has a severity cap
(at most 0.6, see `Signal::severity_cap`), so client evidence alone never
reaches the range where a policy acts without server side evidence.

## Tier 2: client user mode

Runs inside the game process. Signed heartbeats and the integrity manifest
come from `valkyr-client`; real time detection comes from `valkyr-scan`,
see `realtime-detection.md`. The client never bans and never blocks: it
reports typed, signed findings and the server weighs them.

## Tier 3: kernel assisted sensor

Off by default. The player turns it on from a consent screen in the
companion app that says exactly what it does, and removes it with one
click. It runs only while a protected game runs.

| Platform | Mechanism | Document |
|---|---|---|
| Windows | KMDF driver: handle right stripping, remote thread and driver load reports | `kernel-sensor.md` |
| Linux | eBPF LSM `ptrace_access_check` plus tracepoints | `kernel-sensor.md` |
| macOS | Endpoint Security system extension (design) | `macos-endpoint-security.md` |

## The game policy

```toml
[[game]]
id = "arena"
name = "Arena"
minimum_tier = 2          # 1 or 2
kernel = "optional"       # "off", "optional" or "required"
kernel_bonus = true       # optional only: lower suspicion floor with tier 3
```

* `kernel = "off"`: the sensor is never armed for this game.
* `kernel = "optional"`: players may opt in; nobody is refused without it.
* `kernel = "required"`: only players with an armed sensor are admitted.
  The client explains why and offers the consent screen. Operators should
  require it only for competitive queues and keep a casual queue optional.

A missing tier never bans anybody. It can only make a server refuse to
start a match when the operator requires that tier.
