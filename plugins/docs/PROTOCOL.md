# Integration protocol

Every integration in this tree speaks the same small protocol to a
`valkyr-server`. This page is the contract the SDK cores implement.

## Transport

| Item | Value |
|---|---|
| Ingest | `POST {base_url}/v1/matches/{match_id}/events` with `{"events":[...]}` |
| End of match | `POST {base_url}/v1/matches/{match_id}/end` |
| Verdict polling | `GET {base_url}/v1/actions?since={cursor}` -> `{"actions":[...],"cursor":N}` |
| Health | `GET {base_url}/v1/health` |
| Auth | `Authorization: Bearer <ingest key>` (key needs roles `ingest` and `read`) |
| Body signing | `Valkyr-Signature: t=<unix ms>,v1=<hex HMAC-SHA256(secret, "<t>.<raw body>")>` |

The signature uses the same scheme the server uses for webhooks, so one
verifier works in both directions. Sending it is optional on the wire (an
operator that fronts the server with a reverse proxy can verify it there);
every integration sends it when `signing_secret` is configured. Verdict
webhooks (`Valkyr-Signature`, `Valkyr-Event`, `Valkyr-Delivery`) can be
verified with the `verify_signature` helper of the Node, Python, Go and Java
SDKs.

The response of the ingest call is `{"accepted":N,"verdicts":[...]}`. Each
verdict has `player`, `action` (`none`, `log`, `review`, `shadow_queue`,
`kick`, `restrict`, `ban`), `probability`, `trust`, `flags` and `reason`.
Actions that must outlive one call (kicks of a player that already left,
restrictions) also arrive through the polling queue; integrations dedupe by
the numeric `id` of queue entries.

## Player ids

Valkyr ids are unsigned 64 bit integers. Use the game's stable account id:

| Platform | Id |
|---|---|
| Steam games | SteamID64 |
| Roblox | `UserId` |
| Minecraft Java and Bedrock | `fnv1a64(uuid string, lowercase, with dashes)` |
| Anything without a numeric id | `fnv1a64(account string)` |

`fnv1a64`: offset basis `0xcbf29ce484222325`, prime `0x100000001b3`, over the
UTF-8 bytes. Test vectors: `fnv1a64("valkyr") = 10993481095083297986`,
`fnv1a64("") = 14695981039346656037`. Integrations keep a map from id to the
native player handle so verdicts can be applied.

Ids above 2^53 must not pass through a JSON double. The Node SDK serializes
ids as bare integers and parses them as strings; keep this in mind when
writing a new one.

## Events

All events are the engine's own types (`valkyr-core/src/event.rs`), tagged
with `"type"`:

| Game signal | Valkyr event | Notes |
|---|---|---|
| join, respawn, teleport | `spawn` | resets movement history, carries `team` |
| position tick | `frame` | per player rate limited, `seq` increases per player |
| shot, swing, projectile | `shot` | `target` and `bone` only when the game's own hit detection says so, `latency_ms` is the one way ping |
| ability, skill, spell | `ability` | |
| currency, ammo, score, xp | `economy` | `resource`, `delta`, `balance` after |
| item created, moved, destroyed | `item` | unique item id |
| footsteps, gunfire | `sound` | |
| rating, team, matches played | `profile` | |
| round or match end | `match_end` | integrations also call the `end` endpoint |
| ping, packet loss | `client` signals and `shot.latency_ms` | see below |
| kill, death | `economy` with resource `kills` / `deaths` | balance is the running count |
| chat message | `economy` with resource `chat_messages`, `reason` is `len=<n>` | message text is never sent |

Chat text, IPs and display names never leave the game server. Only the
account id, counters and lengths are sent.

Ping and packet loss: the one way latency goes into every `shot`. Sustained
loss or a ping above `ping_warn_ms` is sent as a `client` event with the
signal `high_ping` or `packet_loss`; these are hints that only raise
suspicion slightly.

Recommended engine configuration for the derived resources:

```toml
[[engine.economy.resources]]
name = "chat_messages"
max_gain_per_minute = 40

[[engine.economy.resources]]
name = "kills"
max_gain_per_minute = 60
```

## Verdict handling

`min_action` (default `review`) is the lowest action that is acted on.

| Verdict action | What an integration does |
|---|---|
| `none`, `log` | log only |
| `review` | notify online admins and keep the evidence (optionally open a case through `POST /v1/review/cases`) |
| `shadow_queue` | tag the player in the game's own way (team, group, matchmaking tag) when the game has one, otherwise log |
| `kick` | kick through the game's admin API |
| `restrict` | temporary ban for `restrict_minutes` where the game has timed bans, otherwise kick |
| `ban` | ban only when `allow_ban = true`, otherwise kick |

Integrations ship with `enforce = false`: verdicts are logged and announced
to admins but nobody is removed. Run a few matches, read the log, then set
`enforce = true`.

## Delivery rules

* batch: up to `batch_size` events (default 50) or `flush_interval_ms`
  (default 500), whichever comes first;
* rate limit: `frame_hz` frames per player (default 4), `shot` and
  `economy` events are not sampled but capped by `max_events_per_second`
  per player (default 60) so a flood of one client cannot fill the queue;
* queue: bounded (`max_queue`, default 5000), oldest events are dropped and
  counted, the game thread never blocks on the network;
* retry: network errors, `5xx` and `429` are retried with exponential
  backoff (`retry_base_ms`, doubling, `max_attempts`, default 5); other
  `4xx` answers are dropped and logged;
* HTTP happens on a worker thread or an async API, never on the tick.

## Terms of service

Integrations are server side only: plugins, mods or scripts that the server
operator installs on the server they run. None of them touches a game
client, reads game memory, or interferes with a game's own anti-cheat. Where
a game's terms forbid server modifications, the integration is not built and
`COMPATIBILITY.md` says so.
