---
title: Configuration
description: Every option of valkyr.toml with its type, default and meaning, generated from the Rust sources so it always matches the binary.
---

`valkyr init` writes a commented `valkyr.toml`. Missing fields keep their defaults and unknown fields are rejected, so a typo fails loudly at start instead of being ignored. The tables on this page are generated from the Rust source at build time.

::: tip Secrets
Keep API keys, webhook secrets and the database password out of version control. The database URL can come from `VALKYR_DATABASE_URL` instead of the file.
:::

## Server

Listener, limits and persistence.

@gen config crates/valkyr-server/src/config.rs ServerSection prefix=server

## API keys

One `[[keys]]` entry per caller. Roles: `ingest` (submit telemetry, client sessions, poll actions), `read` (trust, verdicts, evidence), `review` (jury endpoints), `moderator` (bans, warnings, kicks, appeals, links) and `admin` (everything).

@gen config crates/valkyr-server/src/config.rs KeyConfig prefix=keys

## Webhooks

One `[[webhooks]]` entry per receiver. See [Webhooks](doc:webhooks) for the signature.

@gen config crates/valkyr-server/src/config.rs WebhookConfig prefix=webhooks

## Storage

@gen config crates/valkyr-server/src/config.rs StorageSection prefix=storage

## Review jury

@gen config crates/valkyr-server/src/config.rs ReviewSection prefix=review

## Bans

@gen config crates/valkyr-server/src/config.rs BansSection prefix=bans

## Account links

@gen config crates/valkyr-server/src/config.rs LinksSection prefix=links

## Guard signals

@gen config crates/valkyr-server/src/config.rs GuardSection prefix=guard

## Live stream

@gen config crates/valkyr-server/src/config.rs StreamSection prefix=stream

## Client sessions

@gen config crates/valkyr-server/src/config.rs ClientSection prefix=client

## Engine

Everything under `[engine]` configures `valkyr-core`.

@gen config crates/valkyr-core/src/config.rs Config prefix=engine

### Trust and policy

@gen config crates/valkyr-core/src/trust.rs TrustConfig prefix=engine.trust

@gen config crates/valkyr-core/src/trust.rs Policy prefix=engine.trust.policy

### Movement

@gen config crates/valkyr-core/src/movement.rs MovementConfig prefix=engine.movement

### Combat

@gen config crates/valkyr-core/src/combat.rs CombatConfig prefix=engine.combat

### Aim

@gen config crates/valkyr-core/src/aim.rs AimConfig prefix=engine.aim

### Information

@gen config crates/valkyr-core/src/info.rs InfoConfig prefix=engine.info

### Network

@gen config crates/valkyr-core/src/network.rs NetworkConfig prefix=engine.network

### Economy

@gen config crates/valkyr-core/src/economy.rs EconomyConfig prefix=engine.economy

### Visibility

@gen config crates/valkyr-core/src/visibility.rs CullConfig prefix=engine.visibility

### Server truth

@gen config crates/valkyr-core/src/state.rs StateConfig prefix=engine.state

### Population and accounts

@gen config crates/valkyr-core/src/config.rs PopulationConfig prefix=engine.population

@gen config crates/valkyr-core/src/config.rs AccountConfig prefix=engine.accounts

## The full example

This is `docs/config.example.toml`, the file `valkyr init` is based on.

@gen example-config
