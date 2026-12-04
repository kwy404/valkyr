<p align="center"><img src="../../docs/art/headers/valkyr-store.svg" alt="Node store (Kastor ORM)" width="100%"></p>

# Valkyr: Node store (Kastor ORM)

**English** | [Português](README.pt.md) | [Español](README.es.md) | [日本語](README.ja.md)

An optional store for the Node SDK: a ban cache, a trust cache and an offline queue with a Kastor schema and readable migrations. It falls back to memory with a clear log line when there is no database.

<img src="../../docs/art/icons/platform-js.svg" width="20" height="20" alt=""> Method: npm package, optional Kastor ORM backend  
<img src="../../docs/art/icons/cat-sdk.svg" width="20" height="20" alt=""> Category: SDKs  
<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Status: **Tests pass locally**

## Built with Kastor
Storage is built on [Kastor](https://github.com/kwy404/kastor) (`kastor-orm` 0.2.0 on npm), the TypeScript ORM by the same author, used through a plain TypeScript schema and readable SQL migrations. It is optional.

Frameworks: `Kastor`, `MySQL`, `MariaDB`, `Postgres`, `SQLite`

## <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> How it works

1. <img src="../../docs/art/icons/step-download.svg" width="20" height="20" alt=""> `sdk/node-store`
2. <img src="../../docs/art/icons/step-install.svg" width="20" height="20" alt=""> `your project: npm install ./sdk/node-store`
3. <img src="../../docs/art/icons/step-config.svg" width="20" height="20" alt=""> `options object passed to createStore()`
4. <img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> `[Valkyr]`

## Requirements

- A running Valkyr server (any host the game server can reach).
- Node.js 18.18 or later
- kastor-orm 0.2.0 and a driver (mysql2, pg or better-sqlite3) only when you want a database

## Install

1. Get the folder `sdk/node-store` from this repository (or build it: `npm test`).
2. Install `sdk/node-store` into `your project: npm install ./sdk/node-store` on the server.
3. Start the Valkyr server first (`valkyr-server`), note its URL and ingest key, then start or restart the game server once so `options object passed to createStore()` is created.
4. Edit `options object passed to createStore()`: set `base_url` and `api_key`, and `signing_secret` if you use signing. Leave `enforce` off for the first days.
5. Restart the game server (or reload the plugin) so the settings apply.

## Configure

`options object passed to createStore()`

| Option | Default | Meaning |
|---|---|---|
| `url` | `(none)` | Connection string: mysql://, mariadb://, postgres://, sqlite:path or an oxmysql style string. Empty means memory only. |
| `adapter` | `(none)` | A Kastor adapter you built yourself. Wins over url. |
| `migrate` | `true` | Apply the packaged SQL migrations at start. |
| `maxQueueRows` | `2000` | Cap of queued batches, oldest dropped first. |
| `queueTtlMs` | `600000` | Queued batches older than this are discarded instead of replayed. |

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

## Status

<img src="../../docs/art/icons/step-verify.svg" width="20" height="20" alt=""> Tests pass locally
