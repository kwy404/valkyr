---
title: Threat model
description: What valkyr catches, what it does not, and why. An honest list of attacks against a server side first anti-cheat.
---

valkyr's main line is the server: it can only judge what the server sees. This page lists what that means in practice.

## What it catches well

| Attack | Why it shows |
|---|---|
| Speed hacks, teleports, flying, noclip | Positions break physics the server knows. |
| Blatant aimbots and spin bots | View movement no hand produces; snaps in one tick. |
| Trigger bots | Shots on the tick a target appears, again and again. |
| Rapid fire, no cooldown | The weapon table says what is possible. |
| Silent aim, hits through walls | The claimed hit does not match the view or line of sight. |
| Economy and item exploits | Money and items obey invariants the server keeps. |
| Replay and timing attacks | Sequence numbers and clocks do not add up. |

The evaluation table on the home page shows detection rates and false positives for each of these in simulation.

## What it catches partly

| Attack | Limit |
|---|---|
| Humanized aimbots | Caught over many engagements, rarely in one. In the current simulation about one in five reaches review or stronger within a match. |
| Wallhacks | The statistics alone catch almost none in the current simulation. Culling is the main defense: it removes most of the data a wallhack needs. |
| Radar and ESP | Decoys catch players who react to entities only the cheat shows, but only some of the time. |
| Smurfs and ban evasion | Opt in account checks; they suggest, they do not prove. |

## What it does not catch

- **Information only cheats used with discipline.** A second screen radar with honest aim leaves almost nothing in the telemetry.
- **Hardware cheats** (DMA cards, external aim devices) that produce human looking input. The optional kernel tier and the client layer may notice some; the server alone cannot.
- **Anything your server does not send.** If the game never reports shots, no shot rule can fire.

## Attacks on valkyr itself

| Attack | Defense |
|---|---|
| Forged events from a client | Only the game server holds an `ingest` key. Clients never talk to valkyr-server directly. |
| Forged or replayed client heartbeats | Ed25519 session keys, rotating keys, server nonces and sequence numbers. |
| Killing the client scanner | Silence, a frozen clock and stalled passes are themselves signals. |
| Forged webhooks | HMAC-SHA256 signature with a timestamp and a five minute tolerance. |
| Abuse of the API | Per key roles and rate limits, body size limits, idempotency keys. |
| Jury collusion | Random juror assignment, accuracy tracking and collusion detection. |

## False positives

The design goal is that an honest player is never kicked by one detector. Enforcing actions need evidence from two independent rules or groups, evidence decays, client signals are capped at review, and permanent bans are off unless you enable them. The published simulation counts honest player matches that reached review or a stronger action:

@gen eval-honest

And the detection rate per cheat, in the same matches:

@gen eval-cheats

::: warn Simulation is not reality
The numbers come from a simulator with modeled players. Real players, real latency and real cheats will differ. Run valkyr in log only mode on your servers before you trust it.
:::
