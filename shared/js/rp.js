'use strict';
// Roleplay protections for JavaScript hosts (alt:V, RAGE:MP, any Node server): event firewall,
// state checks, economy guard. Same rules as shared/lua/rp_firewall.lua and rp_state.lua.
// MIT OR Apache-2.0. Keep identical in every package (tools/sync.py).

class Firewall {
  /** o: now(), log(msg), onBlock(info), onStrikes(src, info), onHoneypot(src, name), playerPos(src),
   *  strikesLimit, strikeWindowMs, strict */
  constructor(o) {
    this.o = Object.assign({ strikesLimit: 5, strikeWindowMs: 60000, strict: false, now: Date.now, log() {} }, o);
    this.rules = new Map(); this.honey = new Set(); this.buckets = new Map(); this.last = new Map();
    this.strikes = new Map(); this.ring = []; this.blocked = 0;
  }

  /** spec.args: [{t:'number'|'string'|'boolean'|'object'|'any', min,max,int,maxLen,pattern,oneOf,optional}],
   *  spec.rate {max, perMs}, spec.cooldownMs, spec.near {x,y,z,r}|fn, spec.allow(src) */
  rule(name, spec) { this.rules.set(name, Object.assign({ args: [], rate: { max: 10, perMs: 1000 } }, spec)); }
  honeypot(name) { this.honey.add(name); }

  _block(src, name, reason, severity) {
    this.blocked += 1;
    const now = this.o.now();
    const info = { src, event: name, reason, severity: severity || 0.5, at: now };
    this.ring.push(info);
    if (this.ring.length > 200) this.ring.shift();
    this.o.log(`blocked ${name} from ${src}: ${reason}`);
    if (this.o.onBlock) this.o.onBlock(info);
    let s = this.strikes.get(src);
    if (!s || now - s.first > this.o.strikeWindowMs) { s = { first: now, n: 0 }; this.strikes.set(src, s); }
    s.n += 1;
    if (s.n >= this.o.strikesLimit && this.o.onStrikes) { s.n = 0; this.o.onStrikes(src, info); }
    return { ok: false, reason };
  }

  static _arg(spec, v, i) {
    if (v === undefined || v === null) return spec.optional ? null : `arg${i} missing`;
    const t = spec.t || 'any';
    if (t !== 'any' && typeof v !== t) return `arg${i} is ${typeof v}, want ${t}`;
    if (t === 'number') {
      if (!Number.isFinite(v)) return `arg${i} not finite`;
      if (spec.int && !Number.isInteger(v)) return `arg${i} not an integer`;
      if (spec.min !== undefined && v < spec.min) return `arg${i} below ${spec.min}`;
      if (spec.max !== undefined && v > spec.max) return `arg${i} above ${spec.max}`;
    } else if (t === 'string') {
      if (v.length > (spec.maxLen || 256)) return `arg${i} too long`;
      if (spec.pattern && !new RegExp(spec.pattern).test(v)) return `arg${i} pattern`;
      if (spec.oneOf && !spec.oneOf.includes(v)) return `arg${i} not allowed`;
    } else if (t === 'object' || (t === 'any' && typeof v === 'object')) {
      let keys = 0;
      const walk = (x, d) => {
        if (d > 4) return false;
        for (const k of Object.keys(x)) {
          keys += 1;
          if (keys > (spec.maxKeys || 64)) return false;
          const c = x[k];
          if (typeof c === 'function') return false;
          if (c && typeof c === 'object' && !walk(c, d + 1)) return false;
        }
        return true;
      };
      if (!walk(v, 1)) return `arg${i} object too large`;
    }
    return null;
  }

  /** Returns {ok:true} or {ok:false, reason}. */
  check(src, name, args) {
    if (this.honey.has(name)) return this.hit(src, name);
    const spec = this.rules.get(name);
    if (!spec) return this.o.strict ? this._block(src, name, 'unknown event', 0.4) : { ok: true };
    const now = this.o.now();
    if (args.length > spec.args.length + 1) return this._block(src, name, `too many arguments (${args.length})`, 0.6);
    for (let i = 0; i < spec.args.length; i++) {
      const why = Firewall._arg(spec.args[i], args[i], i + 1);
      if (why) return this._block(src, name, why, 0.7);
    }
    const key = `${src}|${name}`;
    let b = this.buckets.get(key);
    if (!b || now - b.t0 >= spec.rate.perMs) { b = { t0: now, n: 0 }; this.buckets.set(key, b); }
    b.n += 1;
    if (b.n > spec.rate.max) return this._block(src, name, `rate limit ${spec.rate.max}/${spec.rate.perMs}ms`, 0.6);
    if (spec.cooldownMs) {
      const l = this.last.get(key);
      if (l !== undefined && now - l < spec.cooldownMs) return this._block(src, name, 'cooldown', 0.5);
      this.last.set(key, now);
    }
    if (spec.allow && !spec.allow(src)) return this._block(src, name, 'not allowed for this player', 0.8);
    if (spec.near) {
      const zone = typeof spec.near === 'function' ? spec.near(src) : spec.near;
      const pos = this.o.playerPos && this.o.playerPos(src);
      if (zone && pos) {
        const dx = pos.x - zone.x, dy = pos.y - zone.y, dz = pos.z - zone.z;
        if (dx * dx + dy * dy + dz * dz > zone.r * zone.r) return this._block(src, name, 'too far from the action point', 0.8);
      }
    }
    return { ok: true };
  }

  hit(src, name) {
    this._block(src, name, 'honeypot', 1.0);
    if (this.o.onHoneypot) this.o.onHoneypot(src, name);
    return { ok: false, reason: 'honeypot' };
  }

  /** wrap('shop:buy', (src, item, n) => ...) */
  wrap(name, handler) {
    return (src, ...args) => (this.check(src, name, args).ok ? handler(src, ...args) : undefined);
  }

  forget(src) {
    this.strikes.delete(src);
    const p = `${src}|`;
    for (const k of [...this.buckets.keys()]) if (k.startsWith(p)) { this.buckets.delete(k); this.last.delete(k); }
  }

  recent(n = 20) { return this.ring.slice(-n); }
}

const DEFAULTS = {
  maxSpeedFoot: 11, maxSpeedVehicle: 95, teleportSlack: 1.6, teleportMinDist: 30, graceMs: 4000,
  noclipTicks: 4, godmodeHits: 3, maxHealthOver: 0.5, maxArmor: 100,
  spawnPerMinute: { vehicle: 6, object: 20, ped: 4 }, spawnConcurrent: { vehicle: 3, object: 25, ped: 5 },
  explosionPerMinute: 6, firePerMinute: 20,
  blacklist: { vehicle: [], object: [], ped: [], explosion: [], weapon: [] },
};

const finding = (rule, severity, summary) => ({ rule, severity, summary });

class State {
  constructor(cfg) {
    this.c = Object.assign({}, DEFAULTS, cfg || {});
    this.c.blacklist = Object.assign({}, DEFAULTS.blacklist, (cfg && cfg.blacklist) || {});
    this.bl = {};
    for (const k of Object.keys(this.c.blacklist)) this.bl[k] = new Set(this.c.blacklist[k].map(String));
    this.p = new Map();
  }

  _s(player) {
    let s = this.p.get(player);
    if (!s) { s = { hits: 0, noclip: 0, spawns: {}, live: { vehicle: 0, object: 0, ped: 0 }, boom: [], fire: [], grace: 0, pending: 0 }; this.p.set(player, s); }
    return s;
  }

  forget(player) { this.p.delete(player); }
  authorizeMove(player, now, extraMs) { const s = this._s(player); s.grace = now + (extraMs || this.c.graceMs); s.prev = null; s.noclip = 0; }
  damageTaken(player, amount) { if (amount > 0) this._s(player).pending += 1; }

  /** snap: t, pos, health, maxHealth, armor, inVehicle, onGround (false only when known), freeFall,
   *  invincible, spectating, admin */
  observe(player, snap) {
    const c = this.c, s = this._s(player), out = [], prev = s.prev;
    if (snap.admin) { s.prev = snap; return out; }
    if (snap.invincible) out.push(finding('state.godmode_flag', 0.9, 'invincibility flag set outside admin mode'));
    if (snap.maxHealth && snap.health > snap.maxHealth + c.maxHealthOver) out.push(finding('state.health_over_max', 0.8, `health ${snap.health} above max ${snap.maxHealth}`));
    if (snap.armor > c.maxArmor) out.push(finding('state.armor_over_max', 0.8, `armor ${snap.armor} above ${c.maxArmor}`));
    if (snap.spectating) out.push(finding('state.spectate', 0.7, 'spectating without staff rights'));
    if (prev && snap.t > prev.t && snap.t > s.grace) {
      const dt = (snap.t - prev.t) / 1000;
      const dx = snap.pos.x - prev.pos.x, dy = snap.pos.y - prev.pos.y, dz = snap.pos.z - prev.pos.z;
      const dist = Math.sqrt(dx * dx + dy * dy + dz * dz);
      const limit = (snap.inVehicle ? c.maxSpeedVehicle : c.maxSpeedFoot) * c.teleportSlack;
      if (dist > c.teleportMinDist && dist / dt > limit) out.push(finding('state.teleport', 0.9, `moved ${Math.round(dist)} m in ${dt.toFixed(2)} s`));
      const horiz = Math.sqrt(dx * dx + dy * dy) / dt;
      if (!snap.inVehicle && snap.onGround === false && !snap.freeFall && horiz > 2.5 && Math.abs(dz) < 0.3) {
        s.noclip += 1;
        if (s.noclip >= c.noclipTicks) { out.push(finding('state.noclip', 0.85, `level flight on foot for ${s.noclip} ticks`)); s.noclip = 0; }
      } else s.noclip = 0;
      if (prev.health !== undefined && snap.health !== undefined) {
        if (snap.health < prev.health) { s.hits = 0; s.pending = 0; } else if (s.pending > 0) {
          s.hits += s.pending; s.pending = 0;
          if (s.hits >= c.godmodeHits) { out.push(finding('state.godmode_delta', 0.85, `${s.hits} damage events without a health drop`)); s.hits = 0; }
        }
      }
    }
    s.prev = snap;
    return out;
  }

  _prune(list, now) { while (list.length && now - list[0] >= 60000) list.shift(); }

  spawn(player, kind, model, now) {
    const c = this.c, s = this._s(player), out = [];
    if ((this.bl[kind] || new Set()).has(String(model))) out.push(finding('entity.blacklisted_model', 0.95, `${kind} model ${model} is blacklisted`));
    const list = s.spawns[kind] || (s.spawns[kind] = []);
    this._prune(list, now);
    list.push(now);
    if (list.length > (c.spawnPerMinute[kind] || 10)) out.push(finding('entity.spawn_rate', 0.8, `${kind} spawns: ${list.length} in a minute`));
    s.live[kind] = (s.live[kind] || 0) + 1;
    if (s.live[kind] > (c.spawnConcurrent[kind] || 10)) out.push(finding('entity.spawn_live', 0.7, `${s.live[kind]} live ${kind} entities`));
    return out;
  }

  despawn(player, kind) { const s = this._s(player); if (s.live[kind] > 0) s.live[kind] -= 1; }

  explosion(player, type, now) {
    const s = this._s(player), out = [];
    if (this.bl.explosion.has(String(type))) out.push(finding('entity.blacklisted_explosion', 0.95, `explosion type ${type} is blacklisted`));
    this._prune(s.boom, now);
    s.boom.push(now);
    if (s.boom.length > this.c.explosionPerMinute) out.push(finding('entity.explosion_rate', 0.9, `${s.boom.length} explosions in a minute`));
    return out;
  }

  fire(player, now) {
    const s = this._s(player), out = [];
    this._prune(s.fire, now);
    s.fire.push(now);
    if (s.fire.length > this.c.firePerMinute) out.push(finding('entity.fire_rate', 0.8, `${s.fire.length} fires in a minute`));
    return out;
  }

  /** owned: Set of weapon ids as strings, or null when unknown */
  weaponFired(player, weapon, owned) {
    const w = String(weapon), out = [];
    if (this.bl.weapon.has(w)) out.push(finding('weapon.blacklisted', 0.95, `weapon ${w} is blacklisted`));
    else if (owned && !owned.has(w)) out.push(finding('weapon.not_owned', 0.85, `fired ${w} which the server never gave`));
    return out;
  }
}

/** Money, items and payouts. cfg as Config.economy of the Lua packages, camelCase. */
class Economy {
  constructor(cfg, now) {
    this.c = Object.assign({ maxGainPerEvent: { default: 25000 }, maxGainPerMinute: { default: 60000 }, jobPayoutCap: {},
      maxItemsPerMinute: 60, maxItemCountPerEvent: 500, blacklistedItems: [], unexplainedGain: 5000 }, cfg || {});
    this.now = now || Date.now;
    this.tracked = new Map(); this.win = new Map(); this.items = new Map();
  }

  _cap(tbl, account) { return tbl[account] !== undefined ? tbl[account] : tbl.default; }

  /** Returns findings for a change the game applied. */
  change(player, account, delta, balance, reason) {
    const out = [], r = String(reason || '').toLowerCase();
    this.tracked.set(`${player}:${account}`, balance);
    if (delta <= 0) return out;
    if (balance < 0) out.push(finding('economy.negative', 0.7, `${account} balance ${balance}`));
    if (delta > this._cap(this.c.maxGainPerEvent, account)) out.push(finding('economy.gain_event', 0.9, `${account} +${delta} (${reason})`));
    for (const [job, limit] of Object.entries(this.c.jobPayoutCap)) if (r.includes(job) && delta > limit) out.push(finding('economy.job_payout', 0.9, `${job} paid ${delta}, cap ${limit}`));
    const now = this.now(), k = `${player}:${account}`;
    const w = (this.win.get(k) || []).filter((e) => now - e[0] < 60000);
    w.push([now, delta]);
    const sum = w.reduce((a, e) => a + e[1], 0);
    this.win.set(k, sum > this._cap(this.c.maxGainPerMinute, account) ? [] : w);
    if (sum > this._cap(this.c.maxGainPerMinute, account)) out.push(finding('economy.gain_minute', 0.9, `${account} +${sum} in a minute`));
    return out;
  }

  addItem(player, item, count, admin) {
    const out = [], it = String(item).toLowerCase(), now = this.now();
    if (!admin && this.c.blacklistedItems.some((b) => b.toLowerCase() === it)) out.push(finding('economy.blacklisted_item', 0.95, `${it} x${count}`));
    if (count > this.c.maxItemCountPerEvent) out.push(finding('economy.item_count', 0.85, `${it} x${count}`));
    const l = (this.items.get(player) || []).filter((t) => now - t < 60000);
    l.push(now);
    this.items.set(player, l.length > this.c.maxItemsPerMinute ? [] : l);
    if (l.length > this.c.maxItemsPerMinute) out.push(finding('economy.item_rate', 0.8, `${l.length} item additions in a minute`));
    return out;
  }

  /** Balance read by a poller; a jump nothing explained is money injected through another path. */
  poll(player, account, real) {
    const k = `${player}:${account}`, prev = this.tracked.get(k);
    this.tracked.set(k, real);
    if (prev === undefined) return [];
    if (real - prev >= this.c.unexplainedGain) return [finding('economy.unexplained', 0.85, `${account} jumped ${prev} -> ${real} with no hook`)];
    if (real < 0) return [finding('economy.negative', 0.7, `${account} balance ${real}`)];
    return [];
  }

  forget(player) {
    for (const k of [...this.tracked.keys()]) if (k.startsWith(`${player}:`)) { this.tracked.delete(k); this.win.delete(k); }
    this.items.delete(player);
  }
}

module.exports = { Firewall, State, Economy };
