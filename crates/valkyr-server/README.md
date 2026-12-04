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
- Bearer keys with roles: `ingest` (telemetry, client sessions, action polling), `read` (trust,
  verdicts, evidence), `review` (jury), `admin` (everything, including appeals).
- Verdict history per player, an enforcement queue with a cursor (`GET /v1/actions`), and an
  append only audit log (JSON lines on disk plus `GET /v1/audit`).
- Client heartbeat sessions (`valkyr-client`): protocol problems and raised tamper signals become
  low weight `client` evidence, never a verdict on their own.
- Review jury with hidden votes, weighted by juror trust and accuracy, with an evidence snapshot
  per case and a review page at `GET /review`.
- Prometheus metrics at `GET /metrics`, optional state persistence (`state_dir`).

The full contract is in [`docs/openapi.json`](../../docs/openapi.json); webhook bodies are
described by the JSON Schemas in [`docs/schemas`](../../docs/schemas). Every option is shown in
[`docs/config.example.toml`](../../docs/config.example.toml).

## Webhooks

Each request carries `Valkyr-Event`, `Valkyr-Delivery` and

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

## Clocks

Match engines see the `server_time_ms` your game sends. The global ledger, verdict history,
action queue, sessions and review board use the service wall clock (Unix milliseconds), so trust
decays the same way whichever game server reported the evidence.

## Command line

```
valkyr init [--path valkyr.toml] [--force]
valkyr run [--config valkyr.toml]
valkyr simulate [--seed N] [--matches N]
valkyr verify-webhook --secret S --signature "t=..,v1=.." --body-file F [--now-ms N]
valkyr review list|show <case>|vote <case> <cheating|clean|unsure>|close <case> --server URL --token KEY [--juror N]
```

## License

MIT OR Apache-2.0.
