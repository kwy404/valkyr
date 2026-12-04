---
title: Concepts
description: Events, flags, evidence, trust and verdicts. How valkyr turns raw telemetry into a decision you can explain to a player.
---

## Events

The game server describes what happened as events. The core ones:

| Event | What it says |
|---|---|
| `frame` | A player's position, view angles, ground contact and jump input at a server tick. |
| `shot` | A shot with its view angles, the target it claims to hit, the bone and the latency. |
| `ability`, `item`, `economy` | Ability use, item pickups and spends, money changes. |
| `sound`, `spawn`, `profile` | Sounds a player could hear, spawns and long term player statistics. |
| `decoy` | A fake entity the server showed only to one player, to catch wallhacks. |
| `match_end` | Closes a match and its statistics. |

The world geometry (walls and other colliders) is sent once per match with `PUT /v1/matches/{match_id}/world`; it powers line of sight and culling checks.

## Flags and evidence

A detector that sees something wrong raises a **flag**. A flag has a rule id such as `movement.speed`, a severity between 0 and 1, a short summary and a list of **evidence** items: what was measured, the observed value, the limit and the unit. A flag never acts on its own.

## Trust

Every player starts at a small prior probability of cheating (2 percent by default). Each flag adds a log likelihood ratio, the rule's evidence weight scaled by the flag's severity. Evidence decays with a half life (30 minutes by default), repeated flags of one rule saturate, and correlated rules are grouped so that five aim signals do not count as five witnesses.

@gen llr

## Verdicts and actions

The posterior probability picks an action from your policy. The defaults:

| Action | From | What it means |
|---|---|---|
| `log` | 0.1 | Keep the evidence. |
| `review` | 0.6 | Send the case to moderators or the jury. |
| `shadow_queue` | 0.85 | Match the player with other suspects. |
| `kick` | 0.97 | Remove the player from the match. |
| `restrict` | 0.995 | Timed ban, 1440 minutes by default. |
| `ban` | off | Permanent ban, only when you set a threshold. |

Enforcing actions (kick and above) also need evidence from at least two independent rules or groups (`min_rules_for_enforcement`). A verdict built only from client signals is capped at `review`.

## Explanations

Every trust report and verdict carries an explanation: how much log odds each rule and each group contributed. That is what you show a player who asks why, and what a juror reads before voting.

## Determinism

The engine takes time from the events you send and never reads a clock or a random number generator. Record a match, replay it anywhere, and you get the same verdicts. The simulator and the evaluation tables on the home page rely on this.
