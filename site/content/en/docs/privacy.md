---
title: Privacy
description: What valkyr collects, where it is stored, what never leaves the player's machine and how long anything is kept. Written for players and server owners.
---

valkyr is built to judge what a game server already knows, not to look into players' computers.

## For players

- **Most of valkyr runs on the game server.** It reads your movement, aim, shots and in game economy, the same data the server needs to run the game.
- **Nothing is installed on your computer** by valkyr-server or by the game bridges. Nothing runs with admin rights.
- **If a game ships the optional client SDK,** it sends a short, fixed list of signals, listed below, and nothing else.
- **No hardware ids, no user names, no process lists, no screenshots.** Not by the server, not by the client SDK.
- **You can ask why.** Every verdict names the rule, the numbers and the limits. A banned player can appeal.

## What the server stores

| Data | Where | How long |
|---|---|---|
| Player ids chosen by the game | Storage of the server owner | While the player has trust, moderation records or open cases |
| Trust and the evidence behind it | Same | Evidence decays with a half life; records stay until removed |
| Bans, warnings, kicks, appeals | Same | Until revoked or removed by the operator |
| Audit log | Same | Under the operator's retention policy |
| Account links (opt in) | Same, as salted hashes | `retention_days`, 180 by default |

The server owner runs valkyr on their own machines. The valkyr project receives nothing: there is no telemetry, no license server and no cloud service.

## Account links are opt in

Linking accounts (for smurf and ban evasion checks) is off by default. When a game turns it on, identifiers are stored only as hashes mixed with a secret salt per deployment, accounts not seen for `retention_days` are forgotten, and the game decides which identifier kinds it submits.

## The client SDK

When a game uses [valkyr-client](doc:client-sdk), this is the complete list of what a heartbeat may contain, from the crate documentation:

@include crates/valkyr-client/src/lib.rs lines=29-50 strip=//! title=what the client sends lang=text

Two signals are opt in: hashes of unexpected module file names, and hashed titles of windows covering the game. The titles themselves are never sent and the hashes are salted per session, so they cannot be followed across sessions.

## The optional guard layer and kernel tier

The separate valkyr-guard layer and its optional kernel sensor watch the game process for tampering. Local names (module paths, process names, window classes) never leave the machine in clear text: a finding carries an id from the signed pack or a hash salted per session. The kernel tier needs the player's consent and is off unless the game asks for it.

## For server owners

You are the controller of the data your valkyr server stores. Tell your players that you run an anti-cheat, what it looks at and how they can appeal. Keep keys, salts and the database password private, and pick a retention policy for the audit log that fits your law.
