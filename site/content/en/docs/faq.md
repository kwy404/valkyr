---
title: FAQ
description: Short answers about valkyr: kernel drivers, false positives, cost, supported games, Cheat Engine, storage, roleplay servers and how to help.
---

## Is valkyr a kernel anti-cheat?

Not by default. The server tier makes every decision and runs in user mode. The client scanner runs inside the game process without admin rights. The kernel sensor (a KMDF driver on Windows that each studio signs, eBPF on Linux) is off by default, runs only after the player opts in from the tray app, and only adds hints the server weighs. See [protection tiers](doc:protection-tiers).

## Can a server side anti-cheat really catch aimbots?

Blatant ones at once, humanized ones over many engagements. The [evaluation](home:#eval) shows rates per cheat type in simulation, including the ones it misses. See the [ML model](doc:ml-model) and the [threat model](doc:threat-model).

## Will it ban my best players?

It is designed not to. Enforcing actions need evidence from two independent rules or groups, correlated aim signals count as one, evidence decays, and permanent bans are off unless you turn them on. Start in log only mode and watch the verdicts first.

## Does it catch Cheat Engine and injected DLLs?

With the optional valkyr-guard layer, it reports known tools, foreign memory handles, code edits, remote threads and manually mapped modules as signed findings. They are hints: the server still needs its own evidence before it acts.

## Which games does it support?

Any game whose server you control: through a bridge for an existing game, the SDK for your engine, or plain HTTP. See the Games section in the sidebar and [Your own game](doc:your-own-game).

## Does it work with GTA V roleplay servers?

Yes, through server side resources for FiveM, RedM, alt:V and RAGE:MP. The FiveM roleplay resource has adapters for ESX, QBCore, Qbox, ox_core and vRP, an event firewall with honeypots and economy checks.

## Where is the data stored?

On your machines: a single SQLite file by default, or a shared PostgreSQL database for a network of servers. See [Configuration](doc:configuration#storage).

## What does it cost?

Nothing. valkyr is open source under MIT or Apache 2.0, you host it yourself and there is no paid tier.

## Can I use it next to another anti-cheat?

Yes. valkyr only reads server telemetry, so it does not conflict with a client side anti-cheat. Many games should combine both.

## How do I report a bug or a bypass?

Open an issue on [GitHub](https://github.com/kwy404/valkyr/issues). For a bypass that would hurt servers today, ask for a private channel in the issue first instead of posting details.
