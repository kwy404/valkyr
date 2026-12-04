<p align="center"><img src="../../docs/art/headers/league-webhook.svg" alt="Private leagues and tournaments" width="100%"></p>

# Valkyr: Private leagues and tournaments

**English** | [Português](README.pt.md) | [Español](README.es.md) | [日本語](README.ja.md)

Your match server POSTs small JSON events here. The adapter keeps one Valkyr match per league match, checks rosters in tournament mode, forwards verdicts to your admin webhook and posts Discord alerts.

<img src="../../docs/art/icons/platform-js.svg" width="20" height="20" alt=""> Method: webhook adapter (Node, zero dependencies)  
<img src="../../docs/art/icons/cat-league.svg" width="20" height="20" alt=""> Category: Leagues and tournaments  
<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Status: **Tests pass locally**

## <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> How it works

1. <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> `leagues/match-webhook`
2. <img src="../../docs/art/icons/step-install.svg" width="20" height="20" alt=""> `any machine your match servers can reach`
3. <img src="../../docs/art/icons/step-config.svg" width="20" height="20" alt=""> `league.example.json copied to league.json`
4. <img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> `[Valkyr]`

## Requirements

- A running Valkyr server (any host the game server can reach).
- Node.js 18 or later

## Install

1. Get the folder `leagues/match-webhook` from this repository (or build it: `npm test`).
2. Install `leagues/match-webhook` into `any machine your match servers can reach` on the server.
3. Start the Valkyr server first (`valkyr-server`), note its URL and ingest key, then start or restart the game server once so `league.example.json copied to league.json` is created.
4. Edit `league.example.json copied to league.json`: set `base_url` and `api_key`, and `signing_secret` if you use signing. Leave `enforce` off for the first days.
5. Restart the game server (or reload the plugin) so the settings apply.

## Configure

`league.example.json copied to league.json`

| Option | Default | Meaning |
|---|---|---|
| `listen.host / listen.port` | `127.0.0.1 / 7430` | Where the adapter listens. Put a TLS proxy in front when match servers are remote. |
| `valkyr.*` | `see table above` | Connection options (base_url, api_key, signing_secret, min_action, enforce, frame_hz). |
| `hook_secret` | `(empty)` | When set, every POST to /hook/<matchId> must carry X-League-Signature: t=<ms>,v1=<hmac>, built like Valkyr-Signature. |
| `actions_webhook` | `(empty)` | Your match server admin endpoint. Receives {match, player, action, reason, enforce} for kick, restrict and ban. |
| `discord_webhook / locale` | `(empty) / pt` | Discord alerts for verdicts, roster violations and match end. Languages: pt, en, es, ja. |
| `tournament.enabled / rosters / lock_roster / forfeit_on_ban` | `false` | Tournament mode: per match player lists (alert when someone else joins), and optional forfeit tracking after a ban verdict. |

## Events sent to Valkyr

- <img src="../../docs/art/icons/event-join.svg" width="20" height="20" alt=""> Join and leave with a stable account id
- <img src="../../docs/art/icons/event-move.svg" width="20" height="20" alt=""> Movement ticks at a capped rate
- <img src="../../docs/art/icons/event-shot.svg" width="20" height="20" alt=""> Shots, hits and damage
- <img src="../../docs/art/icons/event-kill.svg" width="20" height="20" alt=""> Kills and deaths
- <img src="../../docs/art/icons/event-economy.svg" width="20" height="20" alt=""> Economy and inventory changes
- <img src="../../docs/art/icons/event-chat.svg" width="20" height="20" alt=""> Chat volume for spam signals (text never leaves the server)
- <img src="../../docs/art/icons/event-ping.svg" width="20" height="20" alt=""> Ping and packet loss
- <img src="../../docs/art/icons/event-roster.svg" width="20" height="20" alt=""> Tournament roster and match lifecycle
- <img src="../../docs/art/icons/event-discord.svg" width="20" height="20" alt=""> Discord webhook alerts (Portuguese by default)

## Verdict actions

- <img src="../../docs/art/icons/action-log.svg" width="20" height="20" alt=""> `log`: log
- <img src="../../docs/art/icons/action-review.svg" width="20" height="20" alt=""> `review`: flag for review
- <img src="../../docs/art/icons/action-kick.svg" width="20" height="20" alt=""> `kick`: kick
- <img src="../../docs/art/icons/action-restrict.svg" width="20" height="20" alt=""> `restrict`: timed ban
- <img src="../../docs/art/icons/action-ban.svg" width="20" height="20" alt=""> `ban`: ban (only when allow_ban is on, otherwise a kick)

## Verify it works

1. Look for a `[Valkyr]` line in the server console when it starts.
2. Join with a test account and move around: `GET <base_url>/v1/health` should answer, and the match id from your config should appear in the Valkyr server log with accepted events.
3. Switch `enforce` on only after the verdicts you saw in the log match what you expect.

## Common problems

- **Nothing shows up in Valkyr** Check `base_url` (reachable from the game server, no trailing slash) and that the Valkyr server is running. Look for failed requests in the game console.
- **HTTP 401 or 403** The `api_key` does not match the Valkyr server's ingest key, or `signing_secret` differs from the server's. Copy both again without spaces.
- **Signature rejected after a while** The server clock drifted more than five minutes from the Valkyr server. Enable time sync (NTP) on both machines.
- **Verdicts appear in the log but nobody is kicked** `enforce` is off (the default) or the verdict is below `min_action`. Turn `enforce` on after reviewing the log.
- **A ban verdict only kicked the player** That is `allow_ban=false`, the safe default. Set `allow_ban=true` when you trust the engine on your server.
- **The plugin does not load** Check the requirements above (loader and game versions) and read the first error in the server console: it names the missing dependency.
- **Too many events or high CPU** Lower `frame_hz` (4 is plenty) or raise `batch_size`. The queue is bounded and drops the oldest events instead of slowing the game.

## Limits

- Verdicts are only logged until enforce is switched on (the default is off).

## Status

<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Tests pass locally
