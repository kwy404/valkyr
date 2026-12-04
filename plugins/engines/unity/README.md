<p align="center"><img src="../../docs/art/headers/unity.svg" alt="Unity (dedicated server)" width="100%"></p>

# Valkyr: Unity (dedicated server)

**English** | [Português](README.pt.md) | [Español](README.es.md) | [日本語](README.ja.md)

Drop one component on your dedicated server scene and call its helpers from your gameplay code; verdicts come back on the main thread.

<img src="../../docs/art/icons/platform-csharp.svg" width="20" height="20" alt=""> Method: UPM package, C# MonoBehaviour  
<img src="../../docs/art/icons/cat-engine.svg" width="20" height="20" alt=""> Category: Game engines  
<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Status: **Untested on a real server (CI job configured)**

## <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> How it works

1. <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> `engines/unity`
2. <img src="../../docs/art/icons/step-install.svg" width="20" height="20" alt=""> `Packages/ (Package Manager: Add package from disk)`
3. <img src="../../docs/art/icons/step-config.svg" width="20" height="20" alt=""> `valkyr.cfg in the server working directory`
4. <img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> `[Valkyr]`

## Requirements

- A running Valkyr server (any host the game server can reach).
- Unity 2021.3 or later
- Dedicated Server build target

## Install

1. Get the folder `engines/unity` from this repository.
2. Install `engines/unity` into `Packages/ (Package Manager: Add package from disk)` on the server.
3. Start the Valkyr server first (`valkyr-server`), note its URL and ingest key, then start or restart the game server once so `valkyr.cfg in the server working directory` is created.
4. Edit `valkyr.cfg in the server working directory`: set `base_url` and `api_key`, and `signing_secret` if you use signing. Leave `enforce` off for the first days.
5. Restart the game server (or reload the plugin) so the settings apply.

## Configure

`valkyr.cfg in the server working directory`

| Option | Default | Meaning |
|---|---|---|
| `base_url` | `http://127.0.0.1:7420` | Address of the Valkyr server. |
| `api_key` | `change-me` | Bearer ingest key of the Valkyr server. |
| `signing_secret` | `(empty)` | When set, every request carries a Valkyr-Signature HMAC-SHA256 header. |
| `match_id` | `default` | Name of the Valkyr match this server reports into. Use one per server or per round. |
| `batch_size` | `50` | Events per request. |
| `flush_interval_ms` | `500` | Longest wait before a partial batch is sent. |
| `frame_hz` | `4` | Movement ticks per player per second. |
| `max_events_per_second` | `60` | Per player cap on non-movement events. |
| `max_queue` | `5000` | Bounded queue; the oldest events are dropped and counted when it fills. |
| `max_attempts` | `5` | Retries for network errors, 429 and 5xx (never for other 4xx). |
| `retry_base_ms` | `500` | First retry delay, doubled each attempt. |
| `timeout_ms` | `5000` | HTTP timeout. |
| `poll_interval_ms` | `2000` | How often the verdict action feed is polled. |
| `min_action` | `review` | Lowest verdict action that is acted on: log, review, shadow_queue, kick, restrict, ban. |
| `enforce` | `false` | false: log and tell admins only. true: apply kicks and bans. |
| `allow_ban` | `false` | false: a ban verdict becomes a kick. true: it bans. |
| `restrict_minutes` | `1440` | Length of the timed ban for a restrict verdict. |
| `ping_warn_ms` | `250` | Ping above this is reported as a connection quality signal. |

## Events sent to Valkyr

- <img src="../../docs/art/icons/event-join.svg" width="20" height="20" alt=""> Join and leave with a stable account id
- <img src="../../docs/art/icons/event-move.svg" width="20" height="20" alt=""> Movement ticks at a capped rate
- <img src="../../docs/art/icons/event-shot.svg" width="20" height="20" alt=""> Shots, hits and damage
- <img src="../../docs/art/icons/event-kill.svg" width="20" height="20" alt=""> Kills and deaths
- <img src="../../docs/art/icons/event-economy.svg" width="20" height="20" alt=""> Economy and inventory changes
- <img src="../../docs/art/icons/event-chat.svg" width="20" height="20" alt=""> Chat volume for spam signals (text never leaves the server)
- <img src="../../docs/art/icons/event-ping.svg" width="20" height="20" alt=""> Ping and packet loss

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
- Verdicts are only logged until enforce is switched on (the default is off).

## Status

<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Untested on a real server (CI job configured)
