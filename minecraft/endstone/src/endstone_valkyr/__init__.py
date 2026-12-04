"""Valkyr for Endstone. Server side plugin for Bedrock Dedicated Server. Config: plugins/valkyr/config.toml
equivalent keys are read from config.json (created on first start)."""
import json
import os

from endstone import Player
from endstone.event import (PlayerChatEvent, PlayerDeathEvent, PlayerJoinEvent, PlayerQuitEvent,
                            ActorDamageEvent, event_handler)
from endstone.plugin import Plugin

from .valkyr import ValkyrClient, fnv1a64

DEFAULTS = {
    "base_url": "http://127.0.0.1:7420", "api_key": "change-me", "signing_secret": "",
    "match_id": "endstone-main", "frame_hz": 4, "min_action": "review", "enforce": False,
    "allow_ban": False, "restrict_minutes": 1440,
}


def pid(player):
    return fnv1a64(str(player.unique_id))


class ValkyrPlugin(Plugin):
    prefix = "Valkyr"
    api_version = "0.5"
    name = "valkyr"
    version = "0.1.0"
    description = "Streams server events to Valkyr and applies verdicts"

    def on_enable(self):
        os.makedirs(self.data_folder, exist_ok=True)
        path = os.path.join(self.data_folder, "config.json")
        if not os.path.exists(path):
            with open(path, "w", encoding="utf-8") as f:
                json.dump(DEFAULTS, f, indent=2)
        with open(path, encoding="utf-8") as f:
            cfg = dict(DEFAULTS, **json.load(f))
        self.cfg = cfg
        self.client = ValkyrClient(on_verdict=self._verdict, **cfg)
        self.client.start()
        self.pending = []
        self.register_events(self)
        period = max(1, round(20 / max(1, cfg["frame_hz"])))
        self.server.scheduler.run_task(self, self._tick, delay=period, period=period)

    def on_disable(self):
        self.client.end_match()
        self.client.stop()

    def _tick(self):
        for p in self.server.online_players:
            loc = p.location
            self.client.frame(pid(p), {"x": loc.x, "y": loc.y, "z": loc.z}, loc.yaw, loc.pitch, p.is_on_ground)
            self.client.ping(pid(p), p.ping)
        # verdicts arrive on the worker thread; apply them on the server thread
        todo, self.pending = self.pending, []
        for v in todo:
            self._apply(v)

    def _verdict(self, v, ctx):
        self.pending.append((v, ctx))

    def _apply(self, item):
        v, ctx = item
        for p in self.server.online_players:
            if str(pid(p)) != str(v.get("player")):
                continue
            self.logger.info("verdict %s for %s: %s" % (v.get("action"), p.name, v.get("reason")))
            if not ctx["enforce"]:
                return
            a = v.get("action")
            if a == "ban" and ctx["allow_ban"]:
                self.server.dispatch_command(self.server.command_sender, "ban " + p.name + " valkyr")
            if a in ("kick", "restrict", "ban"):
                p.kick("Removed by the anti-cheat system")

    @event_handler
    def on_join(self, e: PlayerJoinEvent):
        loc = e.player.location
        self.client.spawn(pid(e.player), {"x": loc.x, "y": loc.y, "z": loc.z})

    @event_handler
    def on_chat(self, e: PlayerChatEvent):
        self.client.chat(pid(e.player), len(e.message))

    @event_handler
    def on_death(self, e: PlayerDeathEvent):
        self.client.death(pid(e.player))

    @event_handler
    def on_damage(self, e: ActorDamageEvent):
        src = getattr(e, "damage_source", None)
        actor = getattr(src, "actor", None) if src else None
        if isinstance(actor, Player):
            tgt = pid(e.actor) if isinstance(e.actor, Player) else None
            loc = actor.location
            self.client.shot(pid(actor), 0, loc.yaw, loc.pitch, tgt, "body", actor.ping)
