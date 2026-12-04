"""Valkyr server side SDK for Python 3.8+. Standard library only.

MIT OR Apache-2.0. Protocol: docs/PROTOCOL.md
"""
import hashlib
import hmac
import json
import re
import threading
import time
import urllib.error
import urllib.request
from collections import deque

__all__ = ["ValkyrClient", "fnv1a64", "sign_header", "verify_signature", "action_rank"]

ACTION_ORDER = ["none", "log", "review", "shadow_queue", "kick", "restrict", "ban"]


def action_rank(action):
    return ACTION_ORDER.index(action) if action in ACTION_ORDER else 0


def fnv1a64(text):
    """Stable 64 bit id for account strings (uuid, name)."""
    h = 0xCBF29CE484222325
    for b in str(text).encode("utf-8"):
        h ^= b
        h = (h * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return h


def sign_header(secret, t_ms, body):
    if isinstance(secret, str):
        secret = secret.encode()
    if isinstance(body, str):
        body = body.encode()
    mac = hmac.new(secret, str(t_ms).encode() + b"." + body, hashlib.sha256).hexdigest()
    return "t=%d,v1=%s" % (t_ms, mac)


def verify_signature(secret, header, body, now_ms=None, tolerance_ms=300000):
    """True when a Valkyr-Signature header matches the raw body."""
    if isinstance(secret, str):
        secret = secret.encode()
    if isinstance(body, str):
        body = body.encode()
    t, macs = None, []
    for part in (header or "").split(","):
        k, _, v = part.partition("=")
        k, v = k.strip(), v.strip()
        if k == "t" and v.isdigit():
            t = int(v)
        elif k == "v1":
            macs.append(v)
    if t is None or not macs:
        return False
    now = int(time.time() * 1000) if now_ms is None else now_ms
    if abs(now - t) > tolerance_ms:
        return False
    want = hmac.new(secret, str(t).encode() + b"." + body, hashlib.sha256).hexdigest()
    return any(hmac.compare_digest(want, m.lower()) for m in macs)


def _default_transport(method, url, headers, body, timeout):
    req = urllib.request.Request(url, data=body, method=method, headers=headers)
    try:
        with urllib.request.urlopen(req, timeout=timeout) as r:
            return r.status, r.read().decode("utf-8")
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode("utf-8", "replace")


class ValkyrClient:
    """Batches events, signs and sends them, polls verdicts.

    Create it, call start(), feed events from your game thread, call stop().
    on_verdict(verdict_dict, ctx_dict) is called from the worker thread; hop
    to the game thread before touching game state.
    """

    def __init__(self, base_url="http://127.0.0.1:7420", api_key="", signing_secret="", match_id="default",
                 batch_size=50, flush_interval_ms=500, frame_hz=4, max_events_per_second=60, max_queue=5000,
                 max_attempts=5, retry_base_ms=500, timeout_ms=5000, poll_interval_ms=2000, min_action="review",
                 enforce=False, allow_ban=False, restrict_minutes=1440, ping_warn_ms=250,
                 on_verdict=None, on_error=None, transport=None, now=None, sleep=None):
        self.base_url = base_url.rstrip("/")
        self.api_key = api_key
        self.signing_secret = signing_secret
        self.match_id = match_id
        self.batch_size = batch_size
        self.flush_interval = flush_interval_ms / 1000.0
        self.frame_hz = frame_hz
        self.max_eps = max_events_per_second
        self.max_queue = max_queue
        self.max_attempts = max_attempts
        self.retry_base = retry_base_ms / 1000.0
        self.timeout = timeout_ms / 1000.0
        self.poll_interval = poll_interval_ms / 1000.0
        self.min_action = min_action
        self.enforce = enforce
        self.allow_ban = allow_ban
        self.restrict_minutes = restrict_minutes
        self.ping_warn_ms = ping_warn_ms
        self.on_verdict = on_verdict
        self.on_error = on_error
        self._transport = transport or _default_transport
        self._now = now or (lambda: int(time.time() * 1000))
        self._sleep = sleep or time.sleep
        self._lock = threading.Lock()
        self._queue = deque()
        self._seq = {}
        self._last_frame = {}
        self._budget = {}
        self._counters = {}
        self._seen = set()
        self.dropped = 0
        self.sent = 0
        self.cursor = 0
        self._stop = threading.Event()
        self._threads = []

    # ---- lifecycle ----

    def start(self):
        if self._threads:
            return
        self._stop.clear()
        for fn in (self._flush_loop, self._poll_loop):
            t = threading.Thread(target=fn, name="valkyr", daemon=True)
            t.start()
            self._threads.append(t)

    def stop(self):
        self._stop.set()
        for t in self._threads:
            t.join(timeout=2)
        self._threads = []
        self.flush()

    def _flush_loop(self):
        while not self._stop.wait(self.flush_interval):
            self.flush()

    def _poll_loop(self):
        while not self._stop.wait(self.poll_interval):
            self.poll()

    # ---- event helpers (player ids are ints) ----

    def _push(self, ev):
        with self._lock:
            if len(self._queue) >= self.max_queue:
                self._queue.popleft()
                self.dropped += 1
            self._queue.append(ev)
            full = len(self._queue) >= self.batch_size
        return full

    def _allow(self, player):
        sec = self._now() // 1000
        s, n = self._budget.get(player, (sec, 0))
        if s != sec:
            s, n = sec, 0
        n += 1
        self._budget[player] = (s, n)
        return n <= self.max_eps

    def spawn(self, player, pos, team=0):
        self._push({"type": "spawn", "player": player, "server_time_ms": self._now(), "position": pos, "team": team})

    def frame(self, player, pos, yaw, pitch, on_ground=False, jump=False, client_time_ms=None):
        now = self._now()
        if now - self._last_frame.get(player, 0) < 1000.0 / self.frame_hz:
            return False
        self._last_frame[player] = now
        seq = self._seq.get(player, 0)
        self._seq[player] = seq + 1
        self._push({"type": "frame", "player": player, "seq": seq,
                    "client_time_ms": now if client_time_ms is None else client_time_ms,
                    "server_time_ms": now, "position": pos, "yaw": yaw, "pitch": pitch,
                    "on_ground": bool(on_ground), "jump": bool(jump)})
        return True

    def shot(self, player, weapon=0, yaw=0.0, pitch=0.0, target=None, bone=None, latency_ms=0, client_time_ms=None):
        if not self._allow(player):
            return
        now = self._now()
        ev = {"type": "shot", "player": player, "server_time_ms": now,
              "client_time_ms": now if client_time_ms is None else client_time_ms,
              "weapon": weapon, "yaw": yaw, "pitch": pitch, "latency_ms": latency_ms}
        if target is not None:
            ev["target"] = target
        if bone:
            ev["bone"] = bone
        self._push(ev)

    def ability(self, player, ability):
        if self._allow(player):
            self._push({"type": "ability", "player": player, "server_time_ms": self._now(), "ability": ability})

    def economy(self, player, resource, delta, balance, reason=""):
        if self._allow(player):
            self._push({"type": "economy", "player": player, "server_time_ms": self._now(),
                        "resource": resource, "delta": delta, "balance": balance, "reason": reason})

    def counter(self, player, resource, reason=""):
        n = self._counters.get((player, resource), 0) + 1
        self._counters[(player, resource)] = n
        self.economy(player, resource, 1, n, reason)

    def kill(self, killer):
        self.counter(killer, "kills")

    def death(self, victim):
        self.counter(victim, "deaths")

    def chat(self, player, length):
        self.counter(player, "chat_messages", "len=%d" % length)

    def item(self, item, action, from_player=None, to_player=None):
        ev = {"type": "item", "server_time_ms": self._now(), "item": item, "action": action}
        if from_player is not None:
            ev["from"] = from_player
        if to_player is not None:
            ev["to"] = to_player
        self._push(ev)

    def sound(self, player, pos, radius):
        if self._allow(player):
            self._push({"type": "sound", "player": player, "server_time_ms": self._now(), "position": pos, "radius": radius})

    def profile(self, player, **fields):
        ev = {"type": "profile", "player": player, "server_time_ms": self._now()}
        ev.update(fields)
        self._push(ev)

    def ping(self, player, ping_ms, loss_pct=0.0):
        sig = []
        if ping_ms > self.ping_warn_ms:
            sig.append("high_ping")
        if loss_pct > 5:
            sig.append("packet_loss")
        if sig and self._allow(player):
            self._push({"type": "client", "player": player, "server_time_ms": self._now(), "problems": [], "signals": sig})

    def end_match(self):
        self._push({"type": "match_end", "server_time_ms": self._now()})
        self.flush()
        status, body = self._request("POST", "/v1/matches/%s/end" % self.match_id, b"{}")
        if status == 200:
            self._verdicts(json.loads(body).get("verdicts", []))

    # ---- delivery ----

    def _request(self, method, path, body):
        headers = {"Authorization": "Bearer " + self.api_key, "Content-Type": "application/json"}
        if body is not None and self.signing_secret:
            headers["Valkyr-Signature"] = sign_header(self.signing_secret, self._now(), body)
        url = self.base_url + path
        delay = self.retry_base
        for attempt in range(1, self.max_attempts + 1):
            try:
                status, text = self._transport(method, url, headers, body, self.timeout)
                if status < 300:
                    return status, text
                if status != 429 and status < 500:
                    self._err("valkyr http %d: %s" % (status, text))
                    return None, None
            except Exception as e:  # network error: retry
                if attempt == self.max_attempts:
                    self._err(e)
            if attempt < self.max_attempts:
                self._sleep(delay)
                delay *= 2
        return None, None

    def flush(self):
        while True:
            with self._lock:
                n = min(self.batch_size, len(self._queue))
                batch = [self._queue.popleft() for _ in range(n)]
            if not batch:
                return
            body = json.dumps({"events": batch}, separators=(",", ":")).encode()
            status, text = self._request("POST", "/v1/matches/%s/events" % self.match_id, body)
            if status is None:
                self.dropped += len(batch)
            else:
                self.sent += len(batch)
                self._verdicts(json.loads(text).get("verdicts", []))

    def poll(self):
        status, text = self._request("GET", "/v1/actions?since=%d" % self.cursor, None)
        if status is None:
            return
        data = json.loads(text)
        for a in data.get("actions", []):
            self.cursor = max(self.cursor, a["id"])
            self._verdicts([{"player": a["player"], "action": a["action"], "reason": a.get("reason", "")}])
        self.cursor = max(self.cursor, data.get("cursor", 0))

    def _verdicts(self, items):
        for v in items:
            if action_rank(v.get("action")) < action_rank(self.min_action):
                continue
            key = (v.get("player"), v.get("action"), v.get("server_time_ms") or v.get("reason"))
            if key in self._seen:
                continue
            self._seen.add(key)
            if len(self._seen) > 4096:
                self._seen.clear()
            if self.on_verdict:
                try:
                    self.on_verdict(v, {"enforce": self.enforce, "allow_ban": self.allow_ban,
                                        "restrict_minutes": self.restrict_minutes})
                except Exception as e:
                    self._err(e)

    def _err(self, e):
        if self.on_error:
            self.on_error(e)
