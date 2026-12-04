'use strict';
// Platform independent roleplay glue for JavaScript hosts (alt:V, RAGE:MP): Valkyr client, id map,
// reporting, Discord alerts (Portuguese by default), local ban list, verdict handling, snapshot loop,
// firewall, state and economy checks. A platform adapter supplies the player accessors.
// MIT OR Apache-2.0. Keep identical in every package (tools/sync.py).
const fs = require('fs');
const https = require('https');
const http = require('http');
const { URL } = require('url');
const { ValkyrClient, fnv1a64 } = require('./valkyr.js');
const { Firewall, State, Economy } = require('./rp.js');

const LOCALE = {
  pt: {
    kick: 'Voce foi removido pelo sistema anti-cheat.', banned: 'Voce esta banido deste servidor. Motivo: %s',
    bannedUntil: 'Voce esta banido ate %s. Motivo: %s', title: 'Alerta Valkyr', player: 'Jogador', rule: 'Regra',
    detail: 'Detalhe', severity: 'Gravidade', action: 'Acao', source: 'Origem', logged: 'registrado', kicked: 'removido',
    banned_a: 'banido', review: 'revisao', shadow: 'fila sombra', restricted: 'restrito', admin: '[Valkyr] %s (%s): %s',
  },
  en: {
    kick: 'You were removed by the anti-cheat system.', banned: 'You are banned from this server. Reason: %s',
    bannedUntil: 'You are banned until %s. Reason: %s', title: 'Valkyr alert', player: 'Player', rule: 'Rule',
    detail: 'Detail', severity: 'Severity', action: 'Action', source: 'Source', logged: 'logged', kicked: 'kicked',
    banned_a: 'banned', review: 'review', shadow: 'shadow queue', restricted: 'restricted', admin: '[Valkyr] %s (%s): %s',
  },
  es: {
    kick: 'Fuiste expulsado por el sistema anti-cheat.', banned: 'Estas baneado de este servidor. Motivo: %s',
    bannedUntil: 'Estas baneado hasta %s. Motivo: %s', title: 'Alerta Valkyr', player: 'Jugador', rule: 'Regla',
    detail: 'Detalle', severity: 'Gravedad', action: 'Accion', source: 'Origen', logged: 'registrado', kicked: 'expulsado',
    banned_a: 'baneado', review: 'revision', shadow: 'cola sombra', restricted: 'restringido', admin: '[Valkyr] %s (%s): %s',
  },
};

const fmt = (s, ...a) => { let i = 0; return s.replace(/%s/g, () => String(a[i++])); };

const DEFAULT_CONFIG = {
  locale: 'pt',
  valkyr: { baseUrl: 'http://127.0.0.1:7420', apiKey: 'change-me', signingSecret: '', matchId: 'rp-main', enforce: false, allowBan: false, restrictMinutes: 1440, minAction: 'review', frameHz: 4 },
  localEnforce: false, honeypotAction: 'ban', alertMinSeverity: 0.7, kickMinSeverity: 0.9,
  discord: { webhook: '', username: 'Valkyr', minIntervalMs: 2000, mention: '' },
  banFile: 'valkyr-bans.json',
  firewall: { strict: false, strikesLimit: 5, strikeWindowMs: 60000, events: {}, monitor: {}, honeypots: ['valkyr:bait:giveMoney', 'valkyr:bait:setAdmin', 'valkyr:bait:spawnItem'] },
  state: {}, economy: {},
};

function mergeConfig(user) {
  const c = JSON.parse(JSON.stringify(DEFAULT_CONFIG));
  const m = (a, b) => { for (const k of Object.keys(b || {})) { if (b[k] && typeof b[k] === 'object' && !Array.isArray(b[k]) && a[k] && typeof a[k] === 'object') m(a[k], b[k]); else a[k] = b[k]; } return a; };
  return m(c, user || {});
}

/** adapter: name, players(), account(p) -> stable string, nameOf(p), kick(p, msg), position(p) -> {x,y,z},
 *  health(p), maxHealth(p), armour(p), inVehicle(p), ping(p), isAdmin(p), notify(p, msg),
 *  identifiers(p) -> [strings], setBucket(p, n)?, onGround(p)?, log(msg), now()? */
function createRp(adapter, userConfig, deps) {
  const cfg = mergeConfig(userConfig);
  const L = (k, ...a) => fmt((LOCALE[cfg.locale] || LOCALE.en)[k] || LOCALE.en[k] || k, ...a);
  const now = adapter.now || Date.now;
  const log = (m) => adapter.log(`[valkyr] ${m}`);
  const byId = new Map(); // valkyr id string -> player
  const idOf = new Map(); // player -> id string
  const sent = (deps && deps.fetch) || null;
  let discordQueue = [], discordBusy = false;
  let bans = [];
  try { bans = JSON.parse(fs.readFileSync(cfg.banFile, 'utf8')); } catch (e) { bans = []; }

  const client = new ValkyrClient(Object.assign({}, cfg.valkyr, {
    onError: (e) => log(`valkyr: ${e.message || e}`),
    onVerdict: (v, ctx) => onVerdict(v, ctx),
    transport: deps && deps.transport,
  }));

  function id(p) {
    let v = idOf.get(p);
    if (v) return v;
    v = fnv1a64('rp:' + adapter.account(p)).toString();
    idOf.set(p, v); byId.set(v, p);
    return v;
  }

  // ---- Discord ----
  function post(embed, high) {
    if (!cfg.discord.webhook) return;
    if (discordQueue.length >= 50) discordQueue.shift();
    const body = JSON.stringify({ username: cfg.discord.username, content: high && cfg.discord.mention ? cfg.discord.mention : undefined, embeds: [embed] });
    discordQueue.push(body);
    pump();
  }
  function pump() {
    if (discordBusy || !discordQueue.length) return;
    discordBusy = true;
    const body = discordQueue.shift();
    const send = (deps && deps.discordSend) || ((b) => {
      const u = new URL(cfg.discord.webhook);
      const req = (u.protocol === 'https:' ? https : http).request(u, { method: 'POST', headers: { 'Content-Type': 'application/json' } }, (r) => r.resume());
      req.on('error', () => {});
      req.end(b);
    });
    try { send(body); } catch (e) { /* alerts are best effort */ }
    setTimeout(() => { discordBusy = false; pump(); }, cfg.discord.minIntervalMs).unref();
  }
  function alert(p, rule, severity, detail, sourceKey, actKey) {
    post({
      title: L('title'), color: severity >= 0.9 ? 15158332 : 15105570,
      fields: [
        { name: L('player'), value: `${adapter.nameOf(p)}`, inline: true }, { name: L('rule'), value: rule, inline: true },
        { name: L('severity'), value: severity.toFixed(2), inline: true }, { name: L('action'), value: L(actKey || 'logged'), inline: true },
        { name: L('source'), value: sourceKey, inline: true }, { name: L('detail'), value: String(detail).slice(0, 900) },
      ],
    }, severity >= 0.9);
  }

  // ---- bans ----
  function saveBans() { try { fs.writeFileSync(cfg.banFile, JSON.stringify(bans)); } catch (e) { log(`ban file: ${e.message}`); } }
  function ban(p, reason, minutes) {
    const until = minutes > 0 ? Math.floor(now() / 1000) + minutes * 60 : 0;
    bans.push({ ids: adapter.identifiers(p), reason, until, name: adapter.nameOf(p) });
    saveBans();
    adapter.kick(p, until ? L('bannedUntil', new Date(until * 1000).toISOString().slice(0, 16), reason) : L('banned', reason));
  }
  /** Returns the kick message when the connecting player is banned, otherwise null. */
  function checkBan(p) {
    const t = Math.floor(now() / 1000);
    bans = bans.filter((b) => b.until === 0 || b.until > t);
    const mine = adapter.identifiers(p);
    for (const b of bans) if (b.ids.some((x) => mine.includes(x))) return b.until ? L('bannedUntil', new Date(b.until * 1000).toISOString().slice(0, 16), b.reason) : L('banned', b.reason);
    return null;
  }

  // ---- reporting ----
  function notifyAdmins(msg) { for (const q of adapter.players()) if (adapter.isAdmin(q)) adapter.notify(q, msg); }

  function report(p, rule, severity, detail, sourceKey) {
    log(`${adapter.nameOf(p)} ${rule} ${severity.toFixed(2)} ${detail}`);
    client.clientSignal(id(p), [`rp:${rule}`]);
    let act = 'logged';
    if (cfg.localEnforce && !adapter.isAdmin(p) && severity >= cfg.kickMinSeverity) {
      if (rule === 'honeypot' && cfg.honeypotAction === 'ban') { ban(p, 'honeypot', 0); act = 'banned_a'; } else if (rule !== 'honeypot' || cfg.honeypotAction !== 'log') { adapter.kick(p, L('kick')); act = 'kicked'; }
    }
    if (severity >= cfg.alertMinSeverity) { alert(p, rule, severity, detail, sourceKey || 'firewall', act); notifyAdmins(L('admin', adapter.nameOf(p), rule, detail)); }
  }

  function onVerdict(v, ctx) {
    const p = byId.get(String(v.player));
    let act = 'review';
    if (v.action === 'shadow_queue') act = 'shadow';
    else if (v.action === 'kick') act = ctx.enforce ? 'kicked' : 'logged';
    else if (v.action === 'restrict') act = ctx.enforce ? 'restricted' : 'logged';
    else if (v.action === 'ban') act = ctx.enforce ? (ctx.allowBan ? 'banned_a' : 'kicked') : 'logged';
    log(`verdict ${v.action} for ${p ? adapter.nameOf(p) : v.player}: ${v.reason || ''}`);
    if (!p) return;
    alert(p, `verdict:${v.action}`, Number(v.probability) || 0.9, v.reason || '', 'valkyr', act);
    notifyAdmins(L('admin', adapter.nameOf(p), v.action, v.reason || ''));
    if (!ctx.enforce) return;
    const run = () => {
      if (v.action === 'shadow_queue' && adapter.setBucket) adapter.setBucket(p, cfg.shadowBucket || 4242);
      else if (v.action === 'kick') adapter.kick(p, L('kick'));
      else if (v.action === 'restrict') ban(p, `valkyr: ${v.reason || ''}`, ctx.restrictMinutes);
      else if (v.action === 'ban') { if (ctx.allowBan) ban(p, `valkyr: ${v.reason || ''}`, 0); else adapter.kick(p, L('kick')); }
    };
    (adapter.runOnMain || ((f) => f()))(run);
  }

  // ---- checks ----
  const firewall = new Firewall({
    now, log, strikesLimit: cfg.firewall.strikesLimit, strikeWindowMs: cfg.firewall.strikeWindowMs, strict: cfg.firewall.strict,
    playerPos: (p) => adapter.position(p),
    onStrikes: (p, info) => report(p, 'firewall.strikes', 0.9, `repeated blocked calls, last: ${info.event} ${info.reason}`, 'firewall'),
    onHoneypot: (p, name) => report(p, 'honeypot', 1.0, name, 'honeypot'),
  });
  for (const [n, s] of Object.entries(cfg.firewall.events)) firewall.rule(n, s);
  for (const [n, s] of Object.entries(cfg.firewall.monitor)) firewall.rule(n, s);
  for (const n of cfg.firewall.honeypots) firewall.honeypot(n);

  const state = new State(cfg.state);
  const economy = new Economy(cfg.economy, now);
  const reportAll = (p, list, src) => { for (const f of list) report(p, f.rule, f.severity, f.summary, src); };

  const api = {
    cfg, client, firewall, state, economy, id, idOf, byId, report, ban, checkBan, L, alert, post, notifyAdmins,
    guard: (name, handler) => firewall.wrap(name, handler),
    onJoin(p) { const pos = adapter.position(p); client.spawn(id(p), pos, 0); state.authorizeMove(id(p), now(), 15000); },
    onLeave(p) {
      const v = idOf.get(p);
      if (v) { byId.delete(v); firewall.forget(p); state.forget(v); economy.forget(v); }
      idOf.delete(p);
    },
    authorizeMove(p, ms) { state.authorizeMove(id(p), now(), ms); },
    onChat(p, text) { client.chat(id(p), String(text).length); },
    onKill(killer, victim) { if (victim) client.death(id(victim)); if (killer && killer !== victim) client.kill(id(killer)); },
    onShot(p, o) { client.shot(id(p), Object.assign({ latencyMs: adapter.ping(p) }, o, { target: o && o.target ? id(o.target) : undefined })); if (o && o.target) state.damageTaken(id(o.target), o.damage || 1); },
    onEconomy(p, account, delta, balance, reason) {
      client.economy(id(p), account, delta, balance, String(reason || '').slice(0, 64));
      reportAll(p, economy.change(id(p), account, delta, balance, reason), 'economy');
    },
    onItem(p, item, count, action, reason) {
      client.economy(id(p), `item:${String(item).toLowerCase()}`, action === 'add' ? count : -count, 0, reason || '');
      if (action === 'add') reportAll(p, economy.addItem(id(p), item, count, adapter.isAdmin(p)), 'economy');
    },
    onBalance(p, account, real) { reportAll(p, economy.poll(id(p), account, real), 'economy'); },
    onExplosion(p, type) { if (adapter.isAdmin(p)) return true; const f = state.explosion(id(p), type, now()); reportAll(p, f, 'entity'); return f.length === 0; },
    onSpawn(p, kind, model) { const f = state.spawn(id(p), kind, model, now()); if (adapter.isAdmin(p)) return true; reportAll(p, f, 'entity'); return f.every((x) => x.severity < 0.7); },
    onWeapon(p, weapon, owned) { if (adapter.isAdmin(p)) return true; const f = state.weaponFired(id(p), weapon, owned); reportAll(p, f, 'entity'); return f.every((x) => x.severity < 0.9); },
    start() {
      client.start();
      const ms = Math.max(100, Math.floor(1000 / (cfg.valkyr.frameHz || 4)));
      api.timer = setInterval(() => {
        const t = now();
        for (const p of adapter.players()) {
          const pid = id(p);
          const snap = {
            t, pos: adapter.position(p), health: adapter.health(p), maxHealth: adapter.maxHealth(p), armor: adapter.armour(p),
            inVehicle: adapter.inVehicle(p), onGround: adapter.onGround ? adapter.onGround(p) : undefined, admin: adapter.isAdmin(p),
          };
          reportAll(p, state.observe(pid, snap), 'state');
          client.frame(pid, snap.pos, 0, 0, snap.onGround !== false, false);
          client.ping(pid, adapter.ping(p), 0);
        }
      }, ms);
      if (api.timer.unref) api.timer.unref();
    },
    async stop() { clearInterval(api.timer); await client.endMatch(); await client.stop(); },
    recentBlocked: (n) => firewall.recent(n),
  };
  return api;
}

module.exports = { createRp, mergeConfig, DEFAULT_CONFIG, LOCALE };
