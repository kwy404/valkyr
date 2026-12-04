---
title: Detectors
description: Every rule valkyr-core ships, grouped by family, with its evidence weight and the summary it writes. Generated from the Rust sources.
---

Each detector is a rule id such as `movement.speed`. The tables below are generated from the source at build time: the rule, its default evidence weight (the log likelihood ratio from `trust.rs`) and the format of the summary it writes into a flag, with numbers shown as N.

::: note Weights are defaults
Weights and thresholds are configurable per game in `valkyr.toml`. See [Configuration](doc:configuration).
:::

## Movement and view

Physics and input limits: speed with a tolerance for latency, teleports, flying and noclip through colliders, jump timing, bunny hop scripts, pitch outside the valid range and spin bots.

@gen rules crates/valkyr-core/src/movement.rs

## Combat

Fire rate and cooldowns from the weapon table, hits through walls, hits out of range and silent aim, where the claimed target is far from where the player was looking.

@gen rules crates/valkyr-core/src/combat.rs

## Aim

Snaps that no wrist produces, trigger bots that fire the tick a target appears, inhuman reaction times and the learned models. The logistic `aim.model` scores per engagement statistics; the sequence model `aim.seq` reads the raw view movement. See [ML model](doc:ml-model).

@gen rules crates/valkyr-core/src/aim.rs

@gen rules crates/valkyr-core/src/seq.rs

## Information advantage

Wallhacks show up as a player who tracks or pre aims enemies they cannot see, far more often than chance. Decoys are fake entities the server shows to one player only; looking at or shooting one is strong evidence.

@gen rules crates/valkyr-core/src/info.rs

## Network and timing

Replayed packets, speed hacks that run the client clock fast, clocks that go backwards, fake lag used to teleport and macros with machine regular timing.

@gen rules crates/valkyr-core/src/network.rs

## Economy

Invariants of money and items: negative balances, values above a ceiling, gains faster than the game allows, duplicated items and client and server balances that disagree.

@gen rules crates/valkyr-core/src/economy.rs

## Server truth

The client claims a value (ammo, health, cooldown) and the server holds the real one. A mismatch or an impossible value is flagged.

@gen rules crates/valkyr-core/src/state.rs

## Accounts

Opt in checks across matches: smurf accounts whose skill jumps far above their history, and ban evasion through gameplay fingerprints of a banned player. Links between accounts are only stored when you enable them.

@gen rules crates/valkyr-core/src/evasion.rs

## Client signals

When you use [valkyr-client](doc:client-sdk) or the valkyr-guard layer, their signals enter as `client.*` rules. They are hints: a verdict built only from client signals is capped at `review`.

## Culling, decoys and honeypots

Detection is not the only defense. valkyr also helps the server send less:

- **Culling** decides which enemies a player could possibly see or hear, so the server never sends the rest. A wallhack cannot show what the client never received.
- **Position fuzzing** adds noise to far away enemies that are only heard.
- **Honeypots** place decoys where only a cheater would look.
