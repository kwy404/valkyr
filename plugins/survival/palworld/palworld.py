"""Valkyr for Palworld dedicated servers through the official REST API (no mod, no game files touched).
Enable it in PalWorldSettings.ini (RESTAPIEnabled=True, RESTAPIPort=8212, AdminPassword set) and keep the
port private. The API gives positions once per poll, ping, level and the Steam id; it has no aim or
shot data, so this integration covers movement, joins, leaves, level jumps and ping. Python 3.8+."""
import base64
import json
import sys
import threading
import time
import urllib.request

from valkyr import ValkyrClient, fnv1a64


def player_key(userid):
    """steam_7656119... -> the SteamID64 as an int, anything else is hashed."""
    s = str(userid)
    if s.startswith("steam_") and s[6:].isdigit():
        return int(s[6:])
    return fnv1a64(s)


class Palworld:
    def __init__(self, cfg, client=None, http=None):
        self.cfg = cfg
        self.http = http or self._http
        self.client = client
        self.known = {}
        self.levels = {}
        self.pending = []
        self.lock = threading.Lock()

    def _http(self, method, path, body=None):
        c = self.cfg["palworld"]
        req = urllib.request.Request("http://%s:%s/v1/api%s" % (c.get("host", "127.0.0.1"), c.get("port", 8212), path),
                                     data=json.dumps(body).encode() if body is not None else None, method=method)
        tok = base64.b64encode(("admin:" + c["admin_password"]).encode()).decode()
        req.add_header("Authorization", "Basic " + tok)
        req.add_header("Content-Type", "application/json")
        with urllib.request.urlopen(req, timeout=5) as r:
            raw = r.read()
            return json.loads(raw) if raw else {}

    def on_verdict(self, v, ctx):
        with self.lock:
            self.pending.append((v, ctx))

    def poll_once(self):
        data = self.http("GET", "/players")
        seen = set()
        for p in data.get("players", []):
            uid = p.get("userId", "")
            key = player_key(uid)
            seen.add(key)
            self.known[key] = uid
            pos = {"x": p.get("location_x", 0) / 100.0, "y": 0.0, "z": p.get("location_y", 0) / 100.0}  # cm to m
            if key not in self.levels:
                self.client.spawn(key, pos)
            self.client.frame(key, pos, 0.0, 0.0, True)
            self.client.ping(key, int(p.get("ping", 0)))
            lvl = int(p.get("level", 0))
            old = self.levels.get(key, lvl)
            if lvl - old >= 3:
                self.client.economy(key, "level", lvl - old, lvl, "level jump in one poll")
            self.levels[key] = lvl
        for k in list(self.levels):
            if k not in seen:
                del self.levels[k]
        self.apply_pending()

    def apply_pending(self):
        with self.lock:
            todo, self.pending = self.pending, []
        for v, ctx in todo:
            a = v.get("action")
            uid = self.known.get(int(v.get("player", 0)))
            print("[valkyr] verdict %s for %s: %s" % (a, uid, v.get("reason", "")))
            if not uid or not ctx.get("enforce") or a not in ("kick", "restrict", "ban"):
                continue
            msg = "Removed by the anti-cheat system"
            if a == "ban" and ctx.get("allow_ban"):
                self.http("POST", "/ban", {"userid": uid, "message": msg})
            else:
                self.http("POST", "/kick", {"userid": uid, "message": msg})


def main(argv):
    cfg = json.load(open(argv[1], encoding="utf-8"))
    v = cfg.get("valkyr", {})
    pw = Palworld(cfg)
    pw.client = ValkyrClient(base_url=v.get("base_url", "http://127.0.0.1:7420"), api_key=v.get("api_key", ""),
                             signing_secret=v.get("signing_secret", ""), match_id=v.get("match_id", "palworld-main"),
                             frame_hz=v.get("frame_hz", 1), min_action=v.get("min_action", "review"),
                             enforce=v.get("enforce", False), allow_ban=v.get("allow_ban", False), on_verdict=pw.on_verdict)
    pw.client.start()
    try:
        while True:
            try:
                pw.poll_once()
            except Exception as e:  # network blips must not stop the loop
                print("[valkyr] poll failed:", e)
            time.sleep(cfg.get("poll_seconds", 1))
    finally:
        pw.client.stop()


if __name__ == "__main__":
    main(sys.argv)
