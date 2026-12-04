"""Valkyr log tailer for servers that only expose a log file and an RCON port (ioquake3 and mods, ARK, and
anything similar). It reads the server log, turns lines into Valkyr events with regex rules, and applies
verdicts through RCON. Server side only. Python 3.8+, stdlib plus valkyr.py (copied from sdk/python)."""
import json
import os
import re
import socket
import struct
import sys
import time

from valkyr import ValkyrClient, fnv1a64

PRESETS = {
    "quake3": {
        "rcon": {"kind": "quake", "kick": "clientkick {slot}", "ban": "banclient {slot}"},
        "rules": [
            {"regex": r"^ClientConnect: (?P<slot>\d+)", "type": "join"},
            {"regex": r"^Kill: (?P<killer>\d+) (?P<victim>\d+) \d+: ", "type": "kill"},
            {"regex": r"^say: (?P<name>.+?): (?P<text>.*)$", "type": "chat"},
            {"regex": r"^ClientUserinfoChanged: (?P<slot>\d+) n\\(?P<name>[^\\]+)\\.*\\cl_guid\\(?P<guid>[0-9A-Fa-f]+)", "type": "identity"},
        ],
    },
    "ark": {
        "rcon": {"kind": "source", "kick": "KickPlayer {id}", "ban": "BanPlayer {id}"},
        "rules": [
            {"regex": r"(?P<name>.+?) \[UniqueNetId:(?P<id>\d+)\] joined this ARK", "type": "join"},
            {"regex": r"(?P<name>.+?) \[UniqueNetId:(?P<id>\d+)\] left this ARK", "type": "leave"},
            {"regex": r"\((?P<id>\d+)\) .*? ?(?P<name>[^:]+): (?P<text>.*)$", "type": "chat"},
            {"regex": r"(?P<name>.+?) \[UniqueNetId:(?P<id>\d+)\].*(was killed|died)", "type": "death"},
        ],
    },
}


def parse_line(rules, line):
    """Returns (rule type, groupdict) for the first rule that matches, else None."""
    for r in rules:
        m = re.search(r["regex"], line)
        if m:
            return r["type"], m.groupdict()
    return None


def pid(value):
    s = str(value)
    return int(s) if s.isdigit() else fnv1a64(s)


class Tailer:
    def __init__(self, cfg, client):
        preset = PRESETS.get(cfg.get("preset", ""), {})
        self.cfg = cfg
        self.client = client
        self.rules = cfg.get("rules") or preset.get("rules", [])
        self.rcon = dict(preset.get("rcon", {}), **cfg.get("rcon", {}))
        self.slots = {}  # slot -> player key (quake style logs identify by slot)
        self.names = {}

    def feed(self, line):
        hit = parse_line(self.rules, line.rstrip("\r\n"))
        if not hit:
            return
        kind, g = hit
        if kind == "identity":
            self.slots[g["slot"]] = g.get("guid") or g["name"]
            return
        key = g.get("id") or self.slots.get(g.get("slot")) or g.get("name") or g.get("slot") or g.get("killer")
        if key is None:
            return
        if kind == "join":
            if g.get("slot"):
                self.slots.setdefault(g["slot"], key)
            self.client.spawn(pid(key), {"x": 0, "y": 0, "z": 0})
        elif kind == "kill":
            k = self.slots.get(g["killer"]) or g["killer"]
            v = self.slots.get(g["victim"]) or g["victim"]
            self.client.kill(pid(k))
            self.client.death(pid(v))
        elif kind == "chat":
            self.client.chat(pid(self.names.get(g.get("name"), key)), len(g.get("text", "")))
        elif kind == "death":
            self.client.death(pid(key))

    def apply(self, verdict, ctx):
        a = verdict.get("action")
        player = str(verdict.get("player"))
        print("[valkyr] verdict %s for %s: %s" % (a, player, verdict.get("reason", "")))
        if not ctx.get("enforce") or a not in ("kick", "restrict", "ban"):
            return
        template = self.rcon.get("ban" if a == "ban" and ctx.get("allow_ban") else "kick")
        if not template:
            return
        slot = next((s for s, k in self.slots.items() if str(pid(k)) == player), "")
        rcon_send(self.rcon, template.format(id=player, slot=slot))


def rcon_send(cfg, command):
    host, port, password = cfg.get("host", "127.0.0.1"), int(cfg.get("port", 27960)), cfg.get("password", "")
    if cfg.get("kind") == "quake":
        pkt = b"\xff\xff\xff\xffrcon " + password.encode() + b" " + command.encode()
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
            s.settimeout(3)
            s.sendto(pkt, (host, port))
        return
    with socket.create_connection((host, port), timeout=5) as s:
        s.sendall(source_packet(1, 3, password))
        s.recv(4096)
        s.sendall(source_packet(2, 2, command))
        s.recv(4096)


def source_packet(pid_, typ, body):
    payload = struct.pack("<ii", pid_, typ) + body.encode() + b"\x00\x00"
    return struct.pack("<i", len(payload)) + payload


def follow(path, poll=0.25):
    with open(path, "r", encoding="utf-8", errors="replace") as f:
        f.seek(0, os.SEEK_END)
        while True:
            line = f.readline()
            if line:
                yield line
            else:
                time.sleep(poll)


def main(argv):
    cfg = json.load(open(argv[1], encoding="utf-8"))
    v = cfg.get("valkyr", {})
    holder = {}
    client = ValkyrClient(base_url=v.get("base_url", "http://127.0.0.1:7420"), api_key=v.get("api_key", ""),
                          signing_secret=v.get("signing_secret", ""), match_id=v.get("match_id", "logtail-main"),
                          min_action=v.get("min_action", "review"), enforce=v.get("enforce", False),
                          allow_ban=v.get("allow_ban", False), on_verdict=lambda a, b: holder["t"].apply(a, b))
    holder["t"] = Tailer(cfg, client)
    client.start()
    try:
        for line in follow(cfg["log_file"]):
            holder["t"].feed(line)
    finally:
        client.stop()


if __name__ == "__main__":
    main(sys.argv)
