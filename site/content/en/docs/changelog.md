---
title: Changelog
description: What changed in valkyr, newest first. The project has not tagged a release yet; this lists the work on main.
---

valkyr has not tagged a release yet. Everything below is on `main` and will be part of 0.1.0.

## Unreleased

### Engine

- Detectors for movement, view, combat, aim, information advantage, network timing, economy and server truth state checks.
- Bayesian trust ledger with evidence decay, saturation, grouped correlated rules and per verdict explanations.
- Logistic aim model and the sequence aim model `aim.seq`, a small 1D convolution network with calibration and occlusion explanations.
- Culling, sound culling, position fuzzing, decoys and honeypot placement helpers.
- Opt in account checks: smurf detection, account links and ban evasion on gameplay fingerprints.
- Deterministic recording and replay.

### Server

- valkyr-server with the v1 HTTP API, API keys with roles, rate limits and idempotency keys.
- Signed webhooks for verdicts, actions, reviews, moderation and guard signals.
- Community review jury with juror accuracy and collusion detection.
- Warnings, kicks, scoped bans, shadow bans, ban waves and appeals.
- Signed guard signals from valkyr-guard, a live event stream, SQLite and PostgreSQL storage.

### Bindings, integrations and tools

- C ABI with `valkyr.h`, and bindings for C++, C# and Godot.
- Server side bridges for existing games.
- Deterministic match simulator and evaluation, published in `docs/data/`.
- `valkyr-train`, a seeded trainer for the sequence model.
- Setup app, native packages, archives and a container image in the release workflow.
