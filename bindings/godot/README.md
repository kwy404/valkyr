# valkyr from Godot 4

Status: **untested example**. Godot was not available where this was
written, so the script has not been run.

`valkyr_bridge.gd` is plain GDScript. It runs on the Godot **dedicated
server** (a headless export, `--headless`) and talks to a `valkyr-server`
next to it over HTTP with `HTTPRequest` nodes, following the valkyr-server
v1 API:

* events are queued and sent in batches to
  `POST /v1/matches/{match_id}/events`;
* enforcement actions are polled from `GET /v1/actions?since=<cursor>` and
  emitted as the `action_received(player, action, reason)` signal;
* `end_match()` calls `POST /v1/matches/{match_id}/end`.

This route was chosen over a GDExtension wrapper of the C library because
it needs no native build per platform and keeps detection in a separate
process that a crashing game server cannot take down. A GDExtension around
`valkyr.h` is possible later (the C header is plain C) but is not provided.

## Use

1. Run `valkyr-server` on the same machine (default
   `http://127.0.0.1:7420`) with an API key that has the `ingest` role.
2. Add `valkyr_bridge.gd` to a node in the server scene (or as an
   autoload) and set `server_url`, `api_key` and `match_id`.
3. From your server side code:

```gdscript
@onready var valkyr = $ValkyrBridge

func _ready():
    valkyr.action_received.connect(_on_valkyr_action)

func _physics_process(_delta):
    for p in players:  # your server side player nodes
        valkyr.report_frame(p.peer_id, p.last_input_client_ms, p.global_position,
            p.rotation.y, p.camera.rotation.x, p.is_on_floor(), p.jumped_this_tick)

func _on_valkyr_action(player: int, action: String, reason: String):
    if action == "kick":
        multiplayer.multiplayer_peer.disconnect_peer(player)
```

## Coordinates

Godot is meters and Y up like valkyr, but a node with `rotation.y = 0`
looks along -Z, while valkyr yaw 0 looks along +Z (90 along +X). The bridge
converts: valkyr yaw = `rad_to_deg(rotation.y) + 180` (wrapped to
-180..180), valkyr pitch = `rad_to_deg(camera.rotation.x)` (positive up in
both). Positions are passed unchanged.

Only `http://` is used; keep valkyr-server on localhost or put it behind a
reverse proxy that terminates TLS.
