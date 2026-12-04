# valkyr-server

The standalone valkyr service. Game servers send telemetry over a small HTTP JSON API and get
explainable verdicts back; trust persists across matches, enforcement decisions can be polled or
pushed as signed webhooks, and a community jury can review evidence in the browser.

```sh
valkyr init                 # writes valkyr.toml with fresh random keys
valkyr run                  # or: valkyr-server --config valkyr.toml
```

Then, with the `ingest` key from `valkyr.toml`:

```sh
curl -s -X POST http://127.0.0.1:7420/v1/matches/m1/events \
  -H "Authorization: Bearer $INGEST_KEY" -H "Content-Type: application/json" \
  -d '{"events":[{"type":"frame","player":7,"seq":1,"client_time_ms":0,"server_time_ms":30,
       "position":{"x":0,"y":0,"z":0},"yaw":0,"pitch":0,"on_ground":true,"jump":false}]}'
```

## What it does

- One detection engine per match plus a global trust ledger, so evidence follows a player
  from match to match and decays over time.
- Bearer keys with roles: `ingest` (telemetry, client sessions, action polling, guard signals),
  `read` (trust, verdicts, evidence, standing, live stream), `review` (jury), `moderator` (bans,
  appeals, warnings, kicks, account links), `admin` (everything). Per key token bucket rate
  limits (429 with `Retry-After`) and `Idempotency-Key` support on every POST (24 h).
- Verdict history per player, an enforcement queue with a cursor (`GET /v1/actions`), and an
  append only audit log (JSON lines on disk plus `GET /v1/audit`).
- Client heartbeat sessions (`valkyr-client`): protocol problems and raised tamper signals become
  low weight `client` evidence, never a verdict on their own.
- Review jury with hidden votes, weighted by juror trust and accuracy, with an evidence snapshot
  per case and a review page at `GET /review`.
- Prometheus metrics at `GET /metrics` and a storage layer with SQLite, PostgreSQL and file
  backends (see Storage below).
- Server truth state checks: `state` events compare what the client claims with the
  authoritative value (`state.mismatch`) and declared bounds (`state.bounds`).

## Moderation

- `POST /v1/bans` with kind `shadow`, `temporary` (`duration_secs`) or `permanent` and a scope
  (`global`, `game:<id>`, `server:<id>`, `league:<id>`). An evidence bundle (recent flags, guard
  signals, replay ids, model scores, trust report) is stored with each ban. `DELETE
  /v1/bans/{id}` unbans, `POST /v1/warnings` and `POST /v1/kicks` cover the lighter actions.
- Ban waves: with `[bans] wave_mode = "interval"` or `"delay"` and `"wave": true`, bans are
  queued (invisible to the player) and activate together, so cheat makers cannot tell which
  build was detected. `GET /v1/waves`, `POST /v1/waves/run` (admin).
- Appeals: `POST /v1/bans/{id}/appeals`, then uphold, overturn (lifts the ban and clears trust)
  or reduce (`POST /v1/appeals/{id}/decision`). With `appeal_jury = true` a review case is opened.
- Policy bans: `[bans] auto` turns enforcing verdicts into bans, `temporary` by default and
  never `permanent` unless configured. Policy bans always go through the wave queue.
- Account linking (`[links]`, off by default): tokens are stored only as salted SHA-256 hashes
  and pruned after `retention_days`. `GET /v1/players/{id}/standing` is the join check: bans in
  effect for the requested scopes plus a ban evasion risk over linked accounts.

## Guard signals and the live stream

`POST /v1/guard/signals` takes Ed25519 signed signal envelopes from a client agent such as
valkyr-guard (schema: [`docs/schemas/guard-signal.schema.json`](../../docs/schemas/guard-signal.schema.json)).
Signals map to `client.guard.<type>` rules and stay hints: a verdict built only from client
evidence is capped at `review` unless a type is listed in `[guard] strong`.

`GET /v1/stream` (role `read`) is a Server-Sent Events feed of every webhook event type, filtered
by `types`, `player` and `match`, with heartbeats and a bounded buffer per client.

The full contract is in [`docs/openapi.json`](../../docs/openapi.json); webhook bodies are
described by the JSON Schemas in [`docs/schemas`](../../docs/schemas). Every option is shown in
[`docs/config.example.toml`](../../docs/config.example.toml).

## Webhooks

Event types: `verdict`, `action`, `review.closed`, `kick`, `warning`, `ban.created`,
`ban.activated`, `ban.updated`, `ban.revoked`, `ban.expired`, `wave.executed`, `appeal.filed`,
`appeal.decided`, `guard.signal`. Each request carries `Valkyr-Event`, `Valkyr-Delivery` and

```
Valkyr-Signature: t=<unix ms>,v1=<hex HMAC-SHA256(secret, "<t>.<raw body>")>
```

Verify it over the raw body and reject timestamps more than five minutes away:
`valkyr_server::verify_signature`, or `valkyr verify-webhook --secret S --signature H --body-file F`.
Failed deliveries (network errors, 5xx, 429) are retried with exponential backoff.

Only `http://` receivers are delivered natively. There is no TLS client in the service on
purpose (no OpenSSL or rustls dependency): for an `https://` receiver, such as a chat webhook,
run a local relay or TLS reverse proxy and point the webhook at its `http://` address. In the
same spirit, expose the API itself through a TLS reverse proxy when it leaves the host.

## Storage

`[storage] backend` picks where bans, appeals, trust and verdict history, the audit log, API
keys, webhooks, rule weights and linked accounts live:

| Backend | Use | Location |
| --- | --- | --- |
| `sqlite` (default) | zero config, one server | `<state_dir>/valkyr.db`, in memory without `state_dir` |
| `postgres` | production, several servers on one database | `VALKYR_DATABASE_URL` (or `storage.url`), optional `storage.schema` |
| `files` | the JSON files of earlier versions | `state_dir` |

The schema is versioned; migrations are embedded in the binary and run on start, or explicitly
with `valkyr migrate` (`--status` prints the version and exits non zero when behind). The
in memory state is the working set: it is loaded on start and saved every
`server.save_interval_secs` and on shutdown, writing only rows that changed; audit entries are
written as they happen. Keys, webhooks and rule weights from the config file are mirrored into
the database on start (keys as SHA-256 hashes); rows an operator adds with `source = 'db'` are
used as well. Several servers can share one PostgreSQL database: each saves the rows it changed,
and the others see them after their next restart.

The postgres client has no TLS (no OpenSSL or rustls dependency): reach the database over a
private network or a local tunnel. Build without the `postgres` cargo feature to leave the client
out entirely.

## Clocks

Match engines see the `server_time_ms` your game sends. The global ledger, verdict history,
action queue, sessions and review board use the service wall clock (Unix milliseconds), so trust
decays the same way whichever game server reported the evidence.

## Command line

```
valkyr init [--path valkyr.toml] [--force]
valkyr run [--config valkyr.toml]
valkyr migrate [--config valkyr.toml] [--status]
valkyr simulate [--seed N] [--matches N]
valkyr verify-webhook --secret S --signature "t=..,v1=.." --body-file F [--now-ms N]
valkyr review list|show <case>|vote <case> <cheating|clean|unsure>|close <case> --server URL --token KEY [--juror N]
```

## License

MIT OR Apache-2.0.
