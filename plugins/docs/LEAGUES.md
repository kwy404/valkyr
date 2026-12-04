# Private leagues and tournaments

Valkyr treats every league match as one Valkyr match id. `leagues/match-webhook` is a small adapter that sits between
your match servers (any game, any host) and a Valkyr server, so a league does not need a plugin per game.

```
match server  --POST /hook/<matchId>-->  match-webhook  --events-->  Valkyr server
                                              |                           |
                                  Discord alerts <--- verdicts ---------+
                                  admin webhook  <--- kick / restrict / ban
```

## Set up a private league

1. Run the Valkyr server and note its URL and ingest key.
2. Copy `leagues/match-webhook/league.example.json` to `league.json`, set `valkyr.base_url` and `valkyr.api_key`,
   then start it with `node adapter.js league.json`. It listens on `127.0.0.1:7430` by default.
3. Put a TLS reverse proxy in front if the match servers are on other machines, and set `hook_secret` so each POST
   must carry `X-League-Signature: t=<ms>,v1=<hex HMAC-SHA256(secret, "<t>.<body>")>`.
4. From the match server (a script, a log shipper or a plugin), POST JSON to `/hook/<matchId>`. One event or
   `{"events": [...]}` per request, up to 200 events.
5. Leave `valkyr.enforce` off for the first matches and watch the alerts. Turn it on, and set `actions_webhook`,
   when you trust what you see.

## Event format

| `type` | Fields | Becomes |
|---|---|---|
| `join` | `player`, optional `x y z` or `pos`, `team` | spawn |
| `position` | `player`, `pos {x,y,z}`, `yaw`, `pitch`, `on_ground` | movement tick (rate limited) |
| `shot` | `player`, `weapon`, `yaw`, `pitch`, `target`, `bone`, `latency_ms` | shot |
| `kill`, `death` | `player` | kill and death counters |
| `chat` | `player`, `length` | chat volume (text is never sent) |
| `economy` | `player`, `resource`, `delta`, `balance`, `reason` | economy event |
| `ping` | `player`, `ping_ms`, `loss_pct` | ping and loss |
| `end` | none | ends the Valkyr match, later events get HTTP 409 |

`player` is a Steam id (digits are used as they are) or any stable account string (hashed with FNV-1a 64).

## Tournament mode

Set `tournament.enabled` and list the allowed players per match:

```json
"tournament": { "enabled": true, "lock_roster": true, "forfeit_on_ban": false,
                "rosters": { "final-1": ["76561198000000001", "76561198000000002"] } }
```

- A `join` from a player who is not on the roster of that match raises a roster alert.
- `forfeit_on_ban` records which players received a ban verdict so your bracket tool can read it.
- Use one match id per map or round (`final-1-map2`) so Valkyr evidence stays separated.

## Discord alerts

Set `discord_webhook` to a Discord channel webhook URL. The adapter posts one short line per verdict, roster
violation and match end. `locale` selects `pt` (default), `en`, `es` or `ja`. It uses a plain webhook, not a bot token,
so there is nothing to host or keep logged in.

## Acting on verdicts

`actions_webhook` receives `{"match", "player", "action", "reason", "enforce"}` for `kick`, `restrict` and `ban`.
Implement it in your match server admin API, or point it at an automation that removes the player. When `enforce`
is false the payload still arrives with `enforce: false`, so you can wire and test the path safely.

## Games with only a log and RCON

Use `leagues/logtail` (presets for ioquake3 and ARK) to turn a server log into events and to apply verdicts through
RCON. It posts straight to Valkyr and can run next to the game server.

Status: the adapter and the log tailer have unit tests that pass locally. Neither has run in front of a real league yet.
