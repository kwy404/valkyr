<p align="center"><img src="../../docs/art/headers/fivem-rp-store.svg" alt="GTA V roleplay database (FiveM, ESX, QBCore, vRP)" width="100%"></p>

# Valkyr: GTA V roleplay database (FiveM, ESX, QBCore, vRP)

**English** | [Português](README.pt.md) | [Español](README.es.md) | [日本語](README.ja.md)

An optional companion for fivem-rp: keeps the ban cache and the trust cache in the database your server already runs (MySQL or MariaDB through the oxmysql convar), with readable SQL migrations. Without it, or without a database, fivem-rp works exactly as before.

<img src="../../docs/art/icons/platform-js.svg" width="20" height="20" alt=""> Method: Optional JS resource using the Kastor ORM  
<img src="../../docs/art/icons/cat-roleplay.svg" width="20" height="20" alt=""> Category: Roleplay  
<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Status: **Syntax or compile checked locally**

## Built with Kastor
Storage is built on [Kastor](https://github.com/kwy404/kastor) (`kastor-orm` 0.2.0 on npm), the TypeScript ORM by the same author, used through a plain TypeScript schema and readable SQL migrations. It is optional.

Frameworks: `ESX`, `QBCore`, `vRP`, `MySQL`, `MariaDB`, `Kastor`

## <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> How it works

1. <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> `roleplay/fivem-rp-store`
2. <img src="../../docs/art/icons/step-install.svg" width="20" height="20" alt=""> `resources/[valkyr]/valkyr-store (add `ensure valkyr-store` before `ensure valkyr-rp`, then run `npm install` inside the folder)`
3. <img src="../../docs/art/icons/step-config.svg" width="20" height="20" alt=""> `convar valkyr_store_url in server.cfg (defaults to mysql_connection_string)`
4. <img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> `[Valkyr]`

## Requirements

- A running Valkyr server (any host the game server can reach).
- FiveM server build 6000 or later
- valkyr-rp (fivem-rp) installed
- Node 22 runtime (FiveM node_version 22)
- A MySQL or MariaDB database is optional

## Install

1. Get the folder `roleplay/fivem-rp-store` from this repository.
2. Install `roleplay/fivem-rp-store` into `resources/[valkyr]/valkyr-store (add 'ensure valkyr-store' before 'ensure valkyr-rp', then run 'npm install' inside the folder)` on the server.
3. Start the Valkyr server first (`valkyr-server`), note its URL and ingest key, then start or restart the game server once so `convar valkyr_store_url in server.cfg (defaults to mysql_connection_string)` is created.
4. Edit `convar valkyr_store_url in server.cfg (defaults to mysql_connection_string)`: set `base_url` and `api_key`, and `signing_secret` if you use signing. Leave `enforce` off for the first days.
5. Restart the game server (or reload the plugin) so the settings apply.

## Configure

`convar valkyr_store_url in server.cfg (defaults to mysql_connection_string)`

| Option | Default | Meaning |
|---|---|---|
| `valkyr_store_url` | `(mysql_connection_string)` | Connection string for the store. When empty the oxmysql convar mysql_connection_string is used, in either of its two formats. |
| `exports` | `AddBan, PeekBan, ActiveBan, RemoveBan, SaveTrust, GetTrust, QueuePush, QueueTake, QueueDone` | Server exports of valkyr-store. fivem-rp calls them when the resource is started and ignores them otherwise. |

## Events sent to Valkyr

- <img src="../../docs/art/icons/event-join.svg" width="20" height="20" alt=""> Join and leave with a stable account id
- <img src="../../docs/art/icons/event-kill.svg" width="20" height="20" alt=""> Kills and deaths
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

- The SQLite path is tested against a real database. The MySQL, MariaDB and Postgres adapters and their migrations are generated and reviewed, but were not run against a live server.
- The offline queue is available to Node code through the SDK. The Lua client of fivem-rp does not use it, only the ban and trust caches are bridged.

## Status

<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Syntax or compile checked locally
