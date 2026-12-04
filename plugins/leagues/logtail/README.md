<p align="center"><img src="../../docs/art/headers/quake3.svg" alt="Quake III Arena and ioquake3 mods" width="100%"></p>

# Valkyr: Quake III Arena and ioquake3 mods

**English** | [Português](README.pt.md) | [Español](README.es.md) | [日本語](README.ja.md)

Reads games.log, maps connects, kills and chat to events and applies verdicts with RCON. Nothing is installed in the game.

<img src="../../docs/art/icons/platform-python.svg" width="20" height="20" alt=""> Method: log tailer with RCON verdicts (preset quake3)  
<img src="../../docs/art/icons/cat-source.svg" width="20" height="20" alt=""> Category: Source, GoldSrc and classic shooters  
<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Status: **Tests pass locally**

Also: ARK: Survival Evolved and Ascended.

## <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> How it works

1. <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> `leagues/logtail`
2. <img src="../../docs/art/icons/step-install.svg" width="20" height="20" alt=""> `any machine that can read the log file`
3. <img src="../../docs/art/icons/step-config.svg" width="20" height="20" alt=""> `logtail.example.json copied to logtail.json`
4. <img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> `[Valkyr]`

## Requirements

- A running Valkyr server (any host the game server can reach).
- Python 3.8 or later
- g_log set to a file and an rconpassword on the game server

## Install

1. Get the folder `leagues/logtail` from this repository (or build it: `python -m unittest discover -s tests`).
2. Install `leagues/logtail` into `any machine that can read the log file` on the server.
3. Start the Valkyr server first (`valkyr-server`), note its URL and ingest key, then start or restart the game server once so `logtail.example.json copied to logtail.json` is created.
4. Edit `logtail.example.json copied to logtail.json`: set `base_url` and `api_key`, and `signing_secret` if you use signing. Leave `enforce` off for the first days.
5. Restart the game server (or reload the plugin) so the settings apply.

## Configure

`logtail.example.json copied to logtail.json`

| Option | Default | Meaning |
|---|---|---|
| `preset` | `quake3` | Built-in rules and RCON style: quake3 or ark. You can also give your own `rules` list of {regex, type} entries. |
| `log_file` | `(required)` | The server log to follow (games.log for ioquake3). |
| `rcon.host / port / password / kind` | `127.0.0.1 / 27960 / - / from preset` | Where verdicts are applied: quake (UDP) or source (TCP) RCON. Command templates: `kick`, `ban`. |
| `valkyr.*` | `see example` | base_url, api_key, signing_secret, match_id, min_action, enforce, allow_ban. |

## Events sent to Valkyr

- <img src="../../docs/art/icons/event-join.svg" width="20" height="20" alt=""> Join and leave with a stable account id
- <img src="../../docs/art/icons/event-kill.svg" width="20" height="20" alt=""> Kills and deaths
- <img src="../../docs/art/icons/event-chat.svg" width="20" height="20" alt=""> Chat volume for spam signals (text never leaves the server)

## Verdict actions

- <img src="../../docs/art/icons/action-log.svg" width="20" height="20" alt=""> `log`: log
- <img src="../../docs/art/icons/action-review.svg" width="20" height="20" alt=""> `review`: flag for review
- <img src="../../docs/art/icons/action-shadow_queue.svg" width="20" height="20" alt=""> `shadow_queue`: shadow queue (tag or move to a separate bucket)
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
- Driven by the server log and RCON: no positions or aim, only what the log prints.
- Verdicts are only logged until enforce is switched on (the default is off).

## Status

<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Tests pass locally
