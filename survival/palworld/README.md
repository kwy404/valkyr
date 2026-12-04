<p align="center"><img src="../../docs/art/headers/palworld.svg" alt="Palworld" width="100%"></p>

# Valkyr: Palworld

**English** | [Português](README.pt.md) | [Español](README.es.md) | [日本語](README.ja.md)

Uses the dedicated server's official REST API: positions, ping and levels once per second, with kick and ban through the same API. No game files are touched.

<img src="../../docs/art/icons/platform-python.svg" width="20" height="20" alt=""> Method: poller using the official REST API (no mod)  
<img src="../../docs/art/icons/cat-survival.svg" width="20" height="20" alt=""> Category: Survival games  
<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Status: **Tests pass locally**

## <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> How it works

1. <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> `survival/palworld`
2. <img src="../../docs/art/icons/step-install.svg" width="20" height="20" alt=""> `any machine that can reach the REST port (keep it private)`
3. <img src="../../docs/art/icons/step-config.svg" width="20" height="20" alt=""> `palworld.example.json copied to palworld.json`
4. <img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> `[Valkyr]`

## Requirements

- A running Valkyr server (any host the game server can reach).
- Palworld dedicated server with RESTAPIEnabled=True and an AdminPassword
- Python 3.8 or later

## Install

1. Get the folder `survival/palworld` from this repository (or build it: `python -m unittest discover -s tests`).
2. Install `survival/palworld` into `any machine that can reach the REST port (keep it private)` on the server.
3. Start the Valkyr server first (`valkyr-server`), note its URL and ingest key, then start or restart the game server once so `palworld.example.json copied to palworld.json` is created.
4. Edit `palworld.example.json copied to palworld.json`: set `base_url` and `api_key`, and `signing_secret` if you use signing. Leave `enforce` off for the first days.
5. Restart the game server (or reload the plugin) so the settings apply.

## Configure

`palworld.example.json copied to palworld.json`

| Option | Default | Meaning |
|---|---|---|
| `palworld.host / port` | `127.0.0.1 / 8212` | The REST API of the dedicated server (RESTAPIPort in PalWorldSettings.ini). Keep it off the public internet. |
| `palworld.admin_password` | `(required)` | The AdminPassword of the server (HTTP basic auth, user admin). |
| `poll_seconds` | `1` | Seconds between player list polls. |
| `valkyr.*` | `see example` | base_url, api_key, signing_secret, match_id, frame_hz, min_action, enforce, allow_ban. |

## Events sent to Valkyr

- <img src="../../docs/art/icons/event-join.svg" width="20" height="20" alt=""> Join and leave with a stable account id
- <img src="../../docs/art/icons/event-move.svg" width="20" height="20" alt=""> Movement ticks at a capped rate
- <img src="../../docs/art/icons/event-economy.svg" width="20" height="20" alt=""> Economy and inventory changes
- <img src="../../docs/art/icons/event-ping.svg" width="20" height="20" alt=""> Ping and packet loss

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

- Server side only: nothing is installed on or read from player machines.
- The server does not expose aim or shot data here: movement, joins and economy only.
- The platform reports no shots to the server here, so aimbot-class detectors have no input.
- Verdicts are only logged until enforce is switched on (the default is off).
- Check the game's current terms of service for hosted-server mods before deploying.

## Status

<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Tests pass locally
