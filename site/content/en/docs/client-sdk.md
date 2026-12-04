---
title: Client SDK
description: valkyr-client, the optional user mode client SDK: signed session heartbeats, build attestation and a few integrity hints, with exactly what it sends.
---

`valkyr-client` is optional. It lives inside your game client, runs in user mode, needs no admin rights and installs nothing. It gives the server three things the server cannot measure itself:

1. **A signed session.** Fresh Ed25519 keys per session, rotated on a schedule, answering server nonces, so heartbeats cannot be forged or replayed.
2. **Build attestation.** The hash of the game build and one root hash over the game's own files, checked against the builds you allow.
3. **Integrity hints.** A debugger attached, hardware breakpoints, a preload library, wall clock jumps, the game's code section changing in memory.

The server never trusts it more than its own evidence: client signals enter as `client.*` flags, and a verdict built only from them is capped at `review`.

## The handshake

The client says hello, the server answers with a challenge, the client sends a signed heartbeat, the server verifies it and reports problems. In a real game the JSON travels over your own network channel to the game server, which relays it to valkyr-server (`POST /v1/sessions` and `POST /v1/sessions/{session_id}/heartbeat`).

@include crates/valkyr-client/examples/heartbeat.rs lines=14-82 title=heartbeat.rs lang=rust

Run it with `cargo run -p valkyr-client --example heartbeat`.

## Exactly what is sent

This table is part of the crate documentation and is included here as written:

@include crates/valkyr-client/src/lib.rs lines=29-50 strip=//! title=valkyr-client/src/lib.rs lang=text

Nothing else is collected: no hardware identifiers, no user names, no process lists, no file lists outside the manifest, no screenshots. See [Privacy](doc:privacy).

## Session settings

@gen config crates/valkyr-server/src/config.rs ClientSection prefix=client

## From other languages

The C ABI exposes the same client session (`valkyr_client_new`, `valkyr_client_hello_json`, `valkyr_client_handle_challenge_json`, `valkyr_client_heartbeat_json`) and the manifest helpers. See the [C](doc:sdk-c), [C++](doc:sdk-cpp) and [C#](doc:sdk-csharp) pages.
