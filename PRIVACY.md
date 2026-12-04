# valkyr privacy

valkyr is built so that fair play does not cost players their privacy. This page lists exactly what moves where: what the optional client SDK sends, what game servers send, what valkyr-server stores and for how long, and what is never collected. It is written from the code (`crates/valkyr-client/src/protocol.rs`, `signals.rs`, `clock.rs`, `crates/valkyr-core/src/event.rs` and the valkyr-server configuration); if this page and the code ever disagree, the code is the truth and this page has a bug.

The operator who runs a valkyr server is the controller of the data it stores. valkyr has no hosted service and sends nothing to its authors.

## Data flow in one picture

```text
player machine                game server (operator)                 valkyr-server (operator)
game + valkyr-client  ----->  relays Hello and Heartbeat  --------->  verifies, keeps session state
(optional)                    sends gameplay events      --------->  detectors, trust, verdicts
                              receives actions          <---------   action queue, webhooks
```

Clients never talk to valkyr-server directly: only the game server holds an API key. valkyr-server does not record client IP addresses.

## What the client SDK sends

Only if the game ships `valkyr-client`. Hex values are lowercase hexadecimal strings: `Hex32` is 32 bytes (64 hex digits), `Hex64` is 64 bytes (128 hex digits).

### Hello (once per session, client to server)

| Field | Type | Content |
|---|---|---|
| `client_key` | Hex32 | ed25519 public key generated fresh for this session; not tied to the machine or the user |
| `build_hash` | Hex32 | SHA-256 of the game build, chosen by the game and compared to the server allow list |
| `manifest_root` | Hex32 | one SHA-256 over the game's own listed files (path, size and hash of each file are combined locally; only the root is sent) |
| `protocol` | u16 | protocol version, currently 1 |

The game server wraps it in `POST /v1/sessions` together with the `player` id (u64) it already uses for that player.

### Challenge (server to client)

| Field | Type | Content |
|---|---|---|
| `session_id` | string | session identifier chosen by the server |
| `nonce` | Hex32 | single use random nonce the next heartbeat must echo |
| `server_time_ms` | u64 | server wall clock, milliseconds since the Unix epoch |
| `rotate_after` | u64 | the client must rotate its key at least every this many heartbeats (0: no requirement) |

### Heartbeat (client to server, one per challenge)

| Field | Type | Content |
|---|---|---|
| `session_id` | string | from the challenge |
| `counter` | u64 | strictly increasing, starts at 1 |
| `nonce` | Hex32 | echo of the latest server nonce |
| `client_time_ms` | u64 | client wall clock, milliseconds since the Unix epoch |
| `monotonic_ms` | u64 | client monotonic clock since the session started |
| `build_hash` | Hex32 | as in Hello |
| `manifest_root` | Hex32 | as in Hello |
| `code_hash` | Hex32 or null | SHA-256 of the game's own in memory code section, when the game passes it |
| `signals` | Signals | see below |
| `next_key` | Hex32 or null | new session public key when rotating, signed by the current key |
| `signature` | Hex64 | ed25519 signature over the SHA-256 of the canonical encoding of the fields above |

### Signals (inside every heartbeat)

Every signal is computed locally. Each simple signal is one state: `not_checked`, `unsupported`, `clear` or `detected`.

| Field | Default | Type | What is sent |
|---|---|---|---|
| `debugger` | on | state | a debugger is attached to the game process |
| `hardware_breakpoints` | on | state | debug registers are set on the collecting thread |
| `timing_anomaly` | on | state | timing of a small fixed workload shows single stepping like stalls |
| `hypervisor` | on | state | the CPU reports a hypervisor; a hint only, never treated as cheating |
| `preload_env` | on | state | `LD_PRELOAD` (Linux) or `DYLD_INSERT_LIBRARIES` (macOS) is set for the game; the value is not sent |
| `unexpected_modules.status` | **opt in** | state | at least one module in the game process is outside the game's allow list |
| `unexpected_modules.count` | **opt in** | u32 | number of unexpected modules |
| `unexpected_modules.name_hashes` | **opt in** | list of Hex32 | SHA-256 of each unexpected module *file name* (lowercase, no directory), deduplicated; never paths, never the allowed modules |
| `overlay_windows.status` | **opt in** | state | a window of another process is layered and click through over the game |
| `overlay_windows.windows[].title_hash` | **opt in** | Hex32 | SHA-256 of a per session random salt followed by the window title; the title is never sent and the hash cannot be joined across sessions |
| `overlay_windows.windows[].topmost`, `layered`, `transparent`, `same_process` | **opt in** | bool each | style flags of each window covering the game |
| `clock.status` | on | state | the wall clock jumped or the speed ratio is out of tolerance |
| `clock.wall_jumps` | on | u32 | number of wall clock jumps larger than the tolerance |
| `clock.max_wall_jump_ms` | on | u64 | largest jump seen |
| `clock.speed_ppm` | on | u64 or null | local monotonic progress per server progress, parts per million |
| `code_drift` | on | state | the game's code section changed since startup |

Opt in signals stay `not_checked` unless the game enables them in `SignalConfig` (`module_allow_list` for modules, `overlay_window` for overlays). The overlay check exists on Windows only; the module check on Windows and Linux. All OS calls live in `valkyr-sys` and look at the current process only.

## What game servers send

Gameplay events the server already has to run the game. Positions are in meters, angles in degrees, times in milliseconds. The game decides which events it sends.

| Event | Fields |
|---|---|
| `frame` | `player`, `seq`, `client_time_ms`, `server_time_ms`, `position`, `yaw`, `pitch`, `on_ground`, `jump` |
| `shot` | `player`, `server_time_ms`, `client_time_ms`, `weapon`, `yaw`, `pitch`, `target`, `bone`, `latency_ms` |
| `ability` | `player`, `server_time_ms`, `ability` |
| `economy` | `player`, `server_time_ms`, `resource`, `delta`, `balance`, `reason` |
| `item` | `server_time_ms`, `item`, `action`, `from`, `to` |
| `sound` | `player`, `server_time_ms`, `position`, `radius` |
| `spawn` | `player`, `server_time_ms`, `position`, `team` |
| `profile` | `player`, `server_time_ms`, optional `rating`, `mouse_step_deg`, `matches_played` |
| `decoy` | `server_time_ms`, `id`, `position`, `shown_to` |
| `match_end` | `server_time_ms` |
| `client` | `player`, `server_time_ms`, `problems`, `signals` (names of heartbeat problems and raised signals) |
| `state` | `player`, `server_time_ms`, `key`, `client_value`, `server_value`, `min`, `max` |

Player ids are opaque unsigned 64 bit numbers chosen by the game (an account id or a hash of one). valkyr never needs a name, an email address or an IP address.

## Opt in data

| Feature | Off by default | What is stored |
|---|---|---|
| Unexpected module check (client) | yes | hashes of module file names, see above |
| Overlay window check (client) | yes | salted title hashes and four flags, see above |
| Account and device links (`[links] enabled`) | yes | `SHA-256(salt, kind, token)` for identifiers the game already tokenized; the raw token is never stored; unused hashes are pruned after `retention_days` (180 by default) |
| Smurf and alt checks (`accounts.smurf`, `accounts.alts`) | yes | per account behavior summaries across matches |
| Guard signals (`[guard] enabled`) | yes | signed signal records from valkyr-guard: type, count, an optional detail of at most 200 characters, observed time |

## What valkyr-server stores

| Data | Where | Retention |
|---|---|---|
| Trust records: per rule evidence (decayed log likelihood ratio, count, last time) and up to 256 recent flags per player | storage backend (SQLite by default) | evidence decays with a 30 minute half life; the record stays until cleared |
| Verdict history | storage backend | the last 100 verdicts per player (`server.verdict_history`), until cleared |
| Live match engines and client sessions | memory | idle matches dropped after 1 hour, idle sessions after 10 minutes (defaults) |
| Population baselines | storage backend | aggregate statistics per skill bracket, not per player |
| Bans with their evidence bundle (recent flags, guard signals, replay ids, model scores, trust report) | storage backend | kept as moderation records; an unban or expiry changes their status |
| Appeals with the player's statement (at most 4000 characters) and the decision | storage backend | kept as moderation records |
| Review cases, evidence snapshots and juror votes | storage backend | kept with the review board |
| Account link hashes (opt in) | storage backend | pruned after `retention_days` without use |
| Audit log: who (key name, never the key) did what to whom | JSON lines file and storage backend | append only, under the operator's retention policy |
| API keys | storage backend (SHA-256 hashes only) and `valkyr.toml` (plain text, keep the file private) | until rotated |

Webhooks send verdicts, actions and moderation events to receivers the operator configures; what happens there is the operator's responsibility.

## What is never collected

- Hardware identifiers, serial numbers, MAC addresses.
- User names, email addresses, real names, location, IP addresses.
- Process lists, window titles, file lists outside the game's own manifest, file contents.
- Screenshots, screen contents, key presses, microphone or camera data, browser data.
- Anything while no protected game runs.

## Retention and deletion

- **Granting an appeal:** a moderator overturns the ban (`POST /v1/appeals/{appeal_id}/decision`), which lifts the ban and clears trust.
- **Clearing a player:** `POST /v1/players/{player}/clear` (admin) deletes the player's trust record and verdict history from memory and from the storage backend, and writes an audit entry.
- **Moderation records** (bans, appeals, review cases) and the **audit log** are kept for accountability. To delete them for a data request, remove the rows from the database (SQLite file or PostgreSQL schema) and the lines from the audit file; there is no API endpoint for that today.
- **Link hashes** expire after `retention_days`.
- Operators should tell their players that they run an anti-cheat, what it looks at and how to appeal, and choose a retention period for the audit log that fits their law.

## valkyr-guard (separate component)

The optional client and kernel tier lives in the separate valkyr-guard project and has its own privacy page. In summary, from its documentation:

- Its real time scanner (`valkyr-scan`, inside the game process) compares local names (module paths, process names, window classes, driver names) on the computer. A match is sent as the id of an entry in a signed list; anything else only as a hash salted per session. It sends counts, sizes, changed sections and yes or no answers, never window titles, file contents, key presses or screen contents. The list of running programs is checked locally and never sent.
- The kernel sensor (Windows driver, Linux eBPF) is off by default, armed only after the player consents in the companion app, and sends only counters (stripped or blocked access attempts, remote threads, risky driver loads). Process ids and hashed program names are shown locally and not sent.
- Nothing runs when no protected game runs. The computer keeps only the local history shown in the companion app and the consent record.

When signals from valkyr-guard reach valkyr-server they are stored as described above under guard signals.

See also [THREAT-MODEL.md](THREAT-MODEL.md) and the website page [Privacy](https://kwy404.github.io/valkyr/docs/privacy.html).
