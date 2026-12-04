---
title: Webhooks
description: Signed webhook events for verdicts, actions, reviews, bans, appeals and guard signals, and how to verify them in Node, Python, Go and C#.
---

valkyr-server can push every decision to your own services: a moderation bot, a chat channel relay or your game backend. Add one `[[webhooks]]` entry per receiver:

```toml
[[webhooks]]
name = "moderation"
url = "http://127.0.0.1:9000/valkyr"
secret = "a long random string"
events = ["verdict", "action", "review.closed", "ban.created", "appeal.filed"]
min_action = "review"
format = "json"   # or "discord"
```

Only `http://` URLs are delivered natively. For an https receiver, run a small local relay or reverse proxy and point `url` at it.

## Event types

`verdict`, `action`, `review.closed`, `kick`, `warning`, `ban.created`, `ban.activated`, `ban.updated`, `ban.revoked`, `ban.expired`, `wave.executed`, `appeal.filed`, `appeal.decided` and `guard.signal`. Each has a JSON Schema in `docs/schemas/` and an entry in the [API reference](doc:api).

A `verdict` event looks like this:

@gen webhook-example verdict

## Headers

| Header | Value |
|---|---|
| `Valkyr-Event` | The event type. |
| `Valkyr-Delivery` | A unique id; retries reuse it, so you can drop duplicates. |
| `Valkyr-Signature` | `t=<unix ms>,v1=<hex HMAC-SHA256(secret, "<t>.<raw body>")>` |

## Verify the signature

Compute the HMAC over the timestamp, a dot and the raw body bytes, compare in constant time, and reject timestamps more than five minutes away from your clock. Verify before parsing the JSON.

@gen webhook-verify

The Node and Python versions were run against signatures from valkyr-server; the Go and C# versions follow the same steps but were not compiled here.

You can also check a captured delivery from the command line:

```sh
valkyr verify-webhook --secret "$SECRET" --signature "t=...,v1=..." --body-file body.json
```

## Retries

Network errors, `5xx` and `429` answers are retried with exponential backoff: `retry_base_ms`, then twice that, up to `max_attempts`. Other `4xx` answers are final. Answer quickly with a 2xx and do slow work afterwards.
