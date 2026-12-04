---
title: Godot
description: valkyr_bridge.gd, a plain GDScript bridge that runs on a Godot 4 headless server and talks to valkyr-server over HTTP.
---

`bindings/godot/valkyr_bridge.gd` is plain GDScript for a Godot 4 dedicated server (a headless export). It talks to a `valkyr-server` next to it over HTTP:

- events are queued and sent in batches to `POST /v1/matches/{match_id}/events`;
- enforcement actions are polled from `GET /v1/actions` and emitted as the `action_received(player, action, reason)` signal;
- `end_match()` closes the match.

This needs no native build per platform and keeps detection in a separate process that a crashing game server cannot take down.

::: warn Untested
Godot was not available where the bridge was written, so the script has not been run. Reports and fixes are welcome.
:::

## Use

1. Run `valkyr-server` on the same machine with an API key that has the `ingest` role.
2. Add `valkyr_bridge.gd` to a node in the server scene, or as an autoload, and set `server_url`, `api_key` and `match_id`.
3. Report frames and act on actions:

@include bindings/godot/README.md fence=gdscript title=server.gd lang=gdscript

## Coordinates

Godot is meters and Y up like valkyr, but a node with `rotation.y = 0` looks along -Z, while valkyr yaw 0 looks along +Z. The bridge converts: valkyr yaw is `rad_to_deg(rotation.y) + 180`, wrapped to the range from -180 to 180, and pitch is `rad_to_deg(camera.rotation.x)`. Positions are passed unchanged.

## The bridge

@include bindings/godot/valkyr_bridge.gd title=valkyr_bridge.gd lang=gdscript
