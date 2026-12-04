'use strict';
// Valkyr server side SDK for Node.js. No dependencies. MIT OR Apache-2.0.
// Protocol: docs/PROTOCOL.md

const crypto = require('crypto');
const http = require('http');
const https = require('https');
const { URL } = require('url');

const FNV_OFFSET = 0xcbf29ce484222325n;
const FNV_PRIME = 0x100000001b3n;
const MASK64 = 0xffffffffffffffffn;

/** Stable 64 bit id for account strings (uuid, name). Returns a BigInt. */
function fnv1a64(text) {
  let h = FNV_OFFSET;
  for (const b of Buffer.from(String(text), 'utf8')) {
    h ^= BigInt(b);
    h = (h * FNV_PRIME) & MASK64;
  }
  return h;
}

/** Wrapper that serializes as a bare JSON integer (ids above 2^53 stay exact). */
class U64 {
  constructor(v) { this.s = BigInt(v).toString(); }
  toJSON() { return '__u64__' + this.s; }
  toString() { return this.s; }
}

function toJson(value) {
  return JSON.stringify(value, (_k, v) => (typeof v === 'bigint' ? '__u64__' + v.toString() : v))
    .replace(/"__u64__(\d+)"/g, '$1');
}

function parseJson(text) {
  // Quote long integers under the keys that carry ids so they stay exact.
  return JSON.parse(text.replace(/"(player|from|to|id)"\s*:\s*(\d{15,})/g, '"$1":"$2"'));
}

function signHeader(secret, tMs, body) {
  const mac = crypto.createHmac('sha256', secret).update(String(tMs) + '.').update(body).digest('hex');
  return 't=' + tMs + ',v1=' + mac;
}

/** Verifies a Valkyr-Signature header. Returns true or false. */
function verifySignature(secret, header, body, nowMs, toleranceMs) {
  const tol = toleranceMs === undefined ? 300000 : toleranceMs;
  let t = null;
  const macs = [];
  for (const part of String(header || '').split(',')) {
    const i = part.indexOf('=');
    if (i < 0) continue;
    const k = part.slice(0, i).trim();
    const v = part.slice(i + 1).trim();
    if (k === 't') t = Number(v);
    else if (k === 'v1') macs.push(v);
  }
  if (t === null || !Number.isFinite(t) || macs.length === 0) return false;
  if (Math.abs((nowMs === undefined ? Date.now() : nowMs) - t) > tol) return false;
  const want = crypto.createHmac('sha256', secret).update(String(t) + '.').update(body).digest();
  return macs.some((m) => {
    if (!/^[0-9a-fA-F]{64}$/.test(m)) return false;
    return crypto.timingSafeEqual(want, Buffer.from(m, 'hex'));
  });
}

const ACTION_ORDER = ['none', 'log', 'review', 'shadow_queue', 'kick', 'restrict', 'ban'];
const actionRank = (a) => Math.max(0, ACTION_ORDER.indexOf(a));

const DEFAULTS = {
  baseUrl: 'http://127.0.0.1:7420',
  apiKey: '',
  signingSecret: '',
  matchId: 'default',
  batchSize: 50,
  flushIntervalMs: 500,
  frameHz: 4,
  maxEventsPerSecond: 60,
  maxQueue: 5000,
  maxAttempts: 5,
  retryBaseMs: 500,
  timeoutMs: 5000,
  pollIntervalMs: 2000,
  minAction: 'review',
  enforce: false,
  allowBan: false,
  restrictMinutes: 1440,
  pingWarnMs: 250,
  onVerdict: null, // (verdict, {enforce}) => void
  onError: null, // (error) => void
  transport: null, // (method, url, headers, body) => Promise<{status, body}>
  now: () => Date.now(),
};

function defaultTransport(method, urlStr, headers, body, timeoutMs) {
  return new Promise((resolve, reject) => {
    const u = new URL(urlStr);
    const lib = u.protocol === 'https:' ? https : http;
    const req = lib.request(u, { method, headers, timeout: timeoutMs }, (res) => {
      const chunks = [];
      res.on('data', (c) => chunks.push(c));
      res.on('end', () => resolve({ status: res.statusCode, body: Buffer.concat(chunks).toString('utf8') }));
    });
    req.on('timeout', () => req.destroy(new Error('timeout')));
    req.on('error', reject);
    if (body) req.write(body);
    req.end();
  });
}

class ValkyrClient {
  constructor(options) {
    this.o = Object.assign({}, DEFAULTS, options || {});
    this.queue = [];
    this.dropped = 0;
    this.sent = 0;
    this.cursor = 0;
    this.seq = new Map(); // player -> next seq
    this.lastFrame = new Map(); // player -> ms
    this.budget = new Map(); // player -> {sec, n}
    this.chatCount = new Map();
    this.counters = new Map(); // `${player}:${resource}` -> running count
    this.timers = [];
    this.flushing = false;
    this.stopped = true;
  }

  start() {
    if (!this.stopped) return;
    this.stopped = false;
    this.timers.push(setInterval(() => this.flush(), this.o.flushIntervalMs));
    this.timers.push(setInterval(() => this.poll(), this.o.pollIntervalMs));
    for (const t of this.timers) if (t.unref) t.unref();
  }

  async stop() {
    this.stopped = true;
    for (const t of this.timers) clearInterval(t);
    this.timers = [];
    await this.flush();
  }

  // ---- event helpers (ids: BigInt | string | number) ----

  _push(ev) {
    if (this.queue.length >= this.o.maxQueue) {
      const gone = this.queue.shift();
      this.dropped += 1;
      this._offline([gone], 'overflow');
    }
    this.queue.push(ev);
    if (this.queue.length >= this.o.batchSize) this.flush();
  }

  _allow(player) {
    const sec = Math.floor(this.o.now() / 1000);
    const k = String(player);
    let b = this.budget.get(k);
    if (!b || b.sec !== sec) { b = { sec, n: 0 }; this.budget.set(k, b); }
    b.n += 1;
    return b.n <= this.o.maxEventsPerSecond;
  }

  spawn(player, pos, team) {
    this._push({ type: 'spawn', player: new U64(player), server_time_ms: this.o.now(), position: pos, team: team || 0 });
  }

  /** Position tick. Dropped when the player is above frame_hz. Returns true when queued. */
  frame(player, pos, yaw, pitch, onGround, jump, clientTimeMs) {
    const now = this.o.now();
    const k = String(player);
    const last = this.lastFrame.get(k) || 0;
    if (now - last < 1000 / this.o.frameHz) return false;
    this.lastFrame.set(k, now);
    const seq = this.seq.get(k) || 0;
    this.seq.set(k, seq + 1);
    this._push({
      type: 'frame', player: new U64(player), seq, client_time_ms: clientTimeMs === undefined ? now : clientTimeMs,
      server_time_ms: now, position: pos, yaw, pitch, on_ground: !!onGround, jump: !!jump,
    });
    return true;
  }

  shot(player, o) {
    if (!this._allow(player)) return;
    const now = this.o.now();
    const ev = {
      type: 'shot', player: new U64(player), server_time_ms: now, client_time_ms: o.clientTimeMs === undefined ? now : o.clientTimeMs,
      weapon: o.weapon || 0, yaw: o.yaw || 0, pitch: o.pitch || 0, latency_ms: o.latencyMs || 0,
    };
    if (o.target !== undefined && o.target !== null) ev.target = new U64(o.target);
    if (o.bone) ev.bone = o.bone;
    this._push(ev);
  }

  ability(player, ability) {
    if (!this._allow(player)) return;
    this._push({ type: 'ability', player: new U64(player), server_time_ms: this.o.now(), ability });
  }

  economy(player, resource, delta, balance, reason) {
    if (!this._allow(player)) return;
    this._push({ type: 'economy', player: new U64(player), server_time_ms: this.o.now(), resource, delta, balance, reason: reason || '' });
  }

  /** Running counter based resource (kills, deaths, chat_messages). */
  counter(player, resource, reason) {
    const k = String(player) + ':' + resource;
    const n = (this.counters.get(k) || 0) + 1;
    this.counters.set(k, n);
    this.economy(player, resource, 1, n, reason);
  }

  kill(killer) { this.counter(killer, 'kills'); }
  death(victim) { this.counter(victim, 'deaths'); }
  chat(player, length) { this.counter(player, 'chat_messages', 'len=' + length); }

  item(item, action, from, to) {
    const ev = { type: 'item', server_time_ms: this.o.now(), item: new U64(item), action };
    if (from !== undefined && from !== null) ev.from = new U64(from);
    if (to !== undefined && to !== null) ev.to = new U64(to);
    this._push(ev);
  }

  sound(player, pos, radius) {
    if (!this._allow(player)) return;
    this._push({ type: 'sound', player: new U64(player), server_time_ms: this.o.now(), position: pos, radius });
  }

  profile(player, o) {
    this._push(Object.assign({ type: 'profile', player: new U64(player), server_time_ms: this.o.now() }, o || {}));
  }

  /** Ping and loss hints. signals: ['high_ping'] and so on. */
  clientSignal(player, signals) {
    this._push({ type: 'client', player: new U64(player), server_time_ms: this.o.now(), problems: [], signals });
  }

  ping(player, pingMs, lossPct) {
    const s = [];
    if (pingMs > this.o.pingWarnMs) s.push('high_ping');
    if (lossPct > 5) s.push('packet_loss');
    if (s.length && this._allow(player)) this.clientSignal(player, s);
  }

  async endMatch() {
    this._push({ type: 'match_end', server_time_ms: this.o.now() });
    await this.flush();
    const r = await this._request('POST', '/v1/matches/' + encodeURIComponent(this.o.matchId) + '/end', '{}');
    if (r && r.status === 200) this._handleVerdicts(parseJson(r.body).verdicts || []);
  }

  // ---- delivery ----

  async _request(method, path, body) {
    const headers = { Authorization: 'Bearer ' + this.o.apiKey, 'Content-Type': 'application/json' };
    if (body && this.o.signingSecret) headers['Valkyr-Signature'] = signHeader(this.o.signingSecret, this.o.now(), body);
    const url = this.o.baseUrl.replace(/\/+$/, '') + path;
    const t = this.o.transport || ((m, u, h, b) => defaultTransport(m, u, h, b, this.o.timeoutMs));
    let delay = this.o.retryBaseMs;
    this.lastFailure = 'unreachable';
    for (let attempt = 1; attempt <= this.o.maxAttempts; attempt++) {
      try {
        const res = await t(method, url, headers, body || null);
        if (res.status < 300) return res;
        if (res.status !== 429 && res.status < 500) { this.lastFailure = 'rejected'; this._err(new Error('valkyr http ' + res.status + ': ' + res.body)); return null; }
      } catch (e) {
        if (attempt === this.o.maxAttempts) this._err(e);
      }
      if (attempt < this.o.maxAttempts) {
        await new Promise((r) => setTimeout(r, delay));
        delay *= 2;
      }
    }
    return null;
  }

  flush() {
    if (this.inflight) return this.inflight;
    if (this.queue.length === 0) return Promise.resolve();
    this.inflight = this._drain().finally(() => { this.inflight = null; });
    return this.inflight;
  }

  async _drain() {
    this.flushing = true;
    try {
      while (this.queue.length > 0) {
        const batch = this.queue.splice(0, this.o.batchSize);
        const body = toJson({ events: batch });
        const res = await this._request('POST', '/v1/matches/' + encodeURIComponent(this.o.matchId) + '/events', body);
        if (res) {
          this.sent += batch.length;
          this._handleVerdicts(parseJson(res.body).verdicts || []);
        } else {
          this.dropped += batch.length;
          this._offline(batch, this.lastFailure);
        }
      }
    } finally {
      this.flushing = false;
    }
  }

  /** Optional onDrop(events, reason): reason is 'unreachable' (retries exhausted), 'overflow' (queue full) or 'rejected' (4xx). */
  _offline(events, reason) {
    if (!this.o.onDrop) return;
    try { this.o.onDrop(events, reason); } catch (e) { this._err(e); }
  }

  /** Puts events that were stored while Valkyr was unreachable (JSON text or parsed) back on the queue. */
  requeue(events) {
    const list = typeof events === 'string' ? parseJson(events) : events;
    for (const ev of list) {
      for (const k of ['player', 'target']) if (typeof ev[k] === 'string' || typeof ev[k] === 'number') ev[k] = new U64(ev[k]);
      this._push(ev);
    }
    return list.length;
  }

  async poll() {
    const res = await this._request('GET', '/v1/actions?since=' + this.cursor, null);
    if (!res) return;
    const data = parseJson(res.body);
    for (const a of data.actions || []) {
      if (a.id > this.cursor) this.cursor = a.id;
      this._handleVerdicts([{ player: a.player, action: a.action, reason: a.reason }]);
    }
    if (typeof data.cursor === 'number' && data.cursor > this.cursor) this.cursor = data.cursor;
  }

  _handleVerdicts(list) {
    for (const v of list) {
      if (actionRank(v.action) < actionRank(this.o.minAction)) continue;
      const key = v.player + ':' + v.action + ':' + (v.server_time_ms || v.reason);
      this._seen = this._seen || new Set();
      if (this._seen.has(key)) continue;
      this._seen.add(key);
      if (this._seen.size > 4096) this._seen.clear();
      if (this.o.onVerdict) {
        try { this.o.onVerdict(v, { enforce: this.o.enforce, allowBan: this.o.allowBan, restrictMinutes: this.o.restrictMinutes }); } catch (e) { this._err(e); }
      }
    }
  }

  _err(e) { if (this.o.onError) this.o.onError(e); }
}

module.exports = { ValkyrClient, fnv1a64, signHeader, verifySignature, toJson, parseJson, U64, actionRank, ACTION_ORDER };
