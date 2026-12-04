# API needs

The dashboard already works against the endpoints valkyr-server ships today
(`docs/openapi.json` in the valkyr repository). This file lists what it still
needs. Every screen that depends on a missing endpoint shows an inline notice
naming it, and the demo mode (`index.html#demo`) shows what the finished
screen looks like with generated data.

Conventions follow the existing API: JSON bodies, `Authorization: Bearer <key>`,
errors as `{"error":{"code","message"}}`, times in milliseconds since the epoch.

## Used today

| Endpoint | Screen |
| --- | --- |
| `GET /v1/health` | Login probe, overview health, connection check |
| `GET /metrics` | Overview KPIs, detections per minute, ingest latency, webhook success |
| `GET /v1/actions?since&limit` | Overview alerts feed |
| `GET /v1/players/{p}/trust`, `/verdicts`, `/evidence` | Player profile (trust, signals, flags) |
| `POST /v1/players/{p}/clear` | Unban and accepted appeals |
| `GET/POST /v1/review/cases`, `GET /v1/review/cases/{id}`, `POST .../votes`, `POST .../close` | Review queue |
| `GET /v1/review/collusion` | Review queue (admin) |
| `GET /v1/audit?limit` | Login role check (admin), audit log tab |

## 1. Sign in (login screen)

The login screen probes `GET /v1/health` on the same origin or the typed URL.
When a server answers, it offers API key sign in (works today) and single sign on:

- `GET /v1/auth/providers` returns `{"providers":[{"id","name","kind":"oidc|saml","start_url"}]}`. No auth.
- `GET /v1/auth/callback/{provider}` finishes the flow and sets an `HttpOnly`, `SameSite=Strict` session cookie.
- `POST /v1/auth/mfa` with `{"code":"123456","remember":true}` completes a pending two factor step. Answers `401 mfa_required` before it.
- `GET /v1/auth/session` returns `{"user":{"name","email","role"},"mfa":true,"expires_ms"}`.
- `POST /v1/auth/logout`.
- Session cookies must be accepted anywhere a Bearer key is, with a CSRF header (`Valkyr-CSRF`) for writes.

## 2. Live data

- `POST /v1/stream/token` returns a short lived token (EventSource cannot send headers).
- `GET /v1/stream?token=` Server Sent Events: `match.update` (positions, yaw, alive, suspicion per player, about 2 Hz), `verdict`, `action`, `flag`, `case.opened`, `case.closed`.
- `GET /v1/matches/live` returns `{"matches":[{"id","game","mode","map","region","started_ms","round","score":[a,b],"server","players":[...]}]}`.
- `GET /v1/stats/online?window=24h` returns `{"points":[{"t","v"}]}`.
- `GET /v1/stats/trust-histogram` returns `{"buckets":[{"label","v"}]}` (20 buckets of 5 trust points).

## 3. Player profile

- `GET /v1/players?q=&limit=` search by name or id prefix: `{"players":[{"id","name","trust","game","action"}]}`.
- `GET /v1/players/{p}/profile`: name, game, region, platform, created_ms, last_seen_ms, matches, online, status.
- `GET /v1/players/{p}/history?days=30`: trust points for the chart.
- `GET /v1/players/{p}/aim`: aim model score per match and the feature contributions of the last score.
- `GET /v1/players/{p}/links`: linked accounts as `{kind, account, hash, confidence, status}`. Hashes only.
- `POST /v1/players/{p}/links/reveal` with a reason; returns identities and writes an audit entry.
- `GET /v1/players/{p}/replays` and `GET /v1/replays/{ref}`: frames `{t, yaw, pitch, tyaw, tpitch, err, on, shot, snap}` at 30 Hz around a flag.
- `POST /v1/players/{p}/actions` with `{"action":"flag|shadow_queue|kick|restrict|ban","reason","duration":"1d|7d|30d|perm"}`. Audited.
- `GET /v1/players/{p}/sanctions`.

## 4. Review board

- `GET /v1/review/jurors`: per juror `{id, name, accuracy, gold, votes, weight}` (the server already tracks accuracy for weighting).
- Case summaries in `GET /v1/review/cases` should include `rules`, `probability`, `votes`, `min_votes`, `priority`, `gold`, and the replay ref.

## 5. Detections and rules

- `GET /v1/config/rules?game=&mode=` returns `{"rules":{"aim.snap":{"on":true,"thr":4}},"policy":{...},"fp":{"aim.snap":[[thr,rate]...]}}`. The `fp` curves are estimated from recent clean traffic; the dashboard uses a built in approximation until they exist.
- `PUT /v1/config/rules` with `{game, mode, rules, policy}`. Validated, versioned, audited.
- `GET /v1/models/aim`: version and score distributions of honest players and confirmed cheaters, for the threshold chart.
- `GET /v1/games` and `PUT /v1/games/{id}/tiers` for protection tiers (server, client heartbeat, external kernel signal).

## 6. Integrations

- `GET /v1/integrations/servers`: per game server `{id, game, region, plugin, version, events_s, p95_ms, players, last_seen_ms, status, key}`. The server sees all of this on ingest already.
- `GET /v1/keys`, `POST /v1/keys` (`{name, roles, juror?}`, secret returned once), `DELETE /v1/keys/{id}`. Today keys live in the config file only.
- `GET /v1/integrations/first-event?key=` for the setup wizard test step (long poll until the first batch from that key).

## 7. Webhooks and alerts

- `GET/POST /v1/webhooks`, `PATCH/DELETE /v1/webhooks/{id}` (`{name, format:"json|discord|slack", url, events, min_action, on}`; secret returned once).
- `POST /v1/webhooks/{id}/test` returns `{"status","latency_ms"}`.
- `GET /v1/webhooks/{id}/deliveries?limit=`: `{id, event, code, attempts, latency_ms, at_ms}`.
- A `slack` format next to `json` and `discord`.
- `GET/PUT /v1/alerts/rules` for operational alerts (detection spike, slow game server, failing webhook, review backlog).

## 8. Bans and appeals

- `GET /v1/bans?q=&status=&action=&game=&cursor=&limit=`.
- `POST /v1/bans/bulk` with `{"ids":[], "op":"revoke|extend", "reason", "days"}`.
- `GET /v1/appeals`, `POST /v1/appeals/{id}/decision` with `{"decision":"accept|deny","reply"}` (accept also clears the player).

## 9. Team

- `GET /v1/team`, `POST /v1/team/invites`, `PATCH /v1/team/{user}` (role), `DELETE /v1/team/{user}`.
- `PUT /v1/team/policy` with `{"require_mfa":true}`.
- Roles owner, admin, moderator, reviewer and viewer for people, mapped onto key roles (viewer to read, reviewer to review, the rest to admin).

## 10. Settings and privacy

- `GET/PUT /v1/settings`: retention days (telemetry, replays, verdicts, evidence, audit) and privacy switches.
- `POST /v1/privacy/requests` with `{"player","type":"export|erase"}` and `GET /v1/privacy/requests/{id}` to download.
- `GET /v1/export?what=bans|audit|signals&format=json|csv`.

## 11. Serving

- valkyr-server could serve this `dist/` folder at `/` (or `/dashboard`) so the login probe finds it on the same origin and no CORS is needed.
- For development against another origin, an opt in `cors_origins` list in the server config.
