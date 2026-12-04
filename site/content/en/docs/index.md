---
title: valkyr documentation
nav: Overview
description: Everything you need to run valkyr, connect a game, read verdicts and act on them. Server side first, open source, optional client and kernel layers.
---

valkyr is an open source anti-cheat that runs next to your game server. The server already knows where every player is, where they look, when they shoot and what they buy. valkyr reads that telemetry, checks it against physics, human limits and statistics, and turns what it finds into explainable verdicts. Nothing has to run with admin rights on the player's machine.

## How the pieces fit

| Piece | What it is | Where it runs |
|---|---|---|
| `valkyr-core` | The detection engine: rules, models and the trust ledger. A Rust library with no I/O. | In process, or inside `valkyr-server` |
| `valkyr-server` | HTTP service around the engine: API keys, webhooks, review jury, bans and appeals, storage. | Your machine, next to the game server |
| `valkyr` CLI | `init`, `run`, `simulate`, `verify-webhook`, `review`. | Wherever you operate the server |
| `valkyr-client` | Optional client SDK: signed session heartbeats and a few integrity hints. User mode. | Inside the game client |
| `valkyr-ffi` | C ABI with `valkyr.h`, used by the C, C++, C# and Godot bindings. | In process |
| Bridges | Server plugins for existing games: Minecraft, FiveM, Rust, CS2 and many more. | Inside the game server |

## Where to start

- **Running a community server?** Read [Quick start](doc:quick-start), then pick your game under Games in the sidebar.
- **Building your own game?** Read [Concepts](doc:concepts) and [Your own game](doc:your-own-game), then the SDK for your engine.
- **Evaluating valkyr?** Read [Detectors](doc:detectors), the [ML model](doc:ml-model) and the [threat model](doc:threat-model) for what it can and cannot catch.
- **Operating it?** [Configuration](doc:configuration), [HTTP API](doc:api), [Webhooks](doc:webhooks) and [Bans and appeals](doc:bans-appeals).

::: note Status
valkyr is young. The engine, server, simulator and bindings are tested in this repository; most game bridges are marked untested until someone runs them on a real server. Every page says which parts were checked and how.
:::

## Principles

- **The server is the authority.** Client signals are hints. They raise suspicion a little and never decide on their own.
- **Every flag is explainable.** It names the rule, the measured values and the limits they were compared to.
- **No single event bans anybody.** Enforcing actions need evidence from several independent rules, evidence decays, and permanent bans are off unless you turn them on.
- **Deterministic.** The engine never reads a clock or a random source, so a recording replays to the same verdicts on any machine.
