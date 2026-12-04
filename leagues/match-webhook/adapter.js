'use strict';
// Generic match server webhook adapter for private leagues and tournaments.
// Your match server (or a log shipper) POSTs small JSON events here; the adapter turns them into Valkyr
// events, keeps one Valkyr match per league match, and forwards verdicts to your admin webhook and Discord.
const http = require('node:http');
const https = require('node:https');
const fs = require('node:fs');
const { ValkyrClient, fnv1a64, verifySignature } = require('./valkyr');

const DEFAULTS = {
  listen: { host: '127.0.0.1', port: 7430 },
  valkyr: { base_url: 'http://127.0.0.1:7420', api_key: 'change-me', signing_secret: '', min_action: 'review', enforce: false, frame_hz: 4 },
  hook_secret: '',             // when set, inbound requests must carry X-League-Signature: t=<ms>,v1=<hmac>
  actions_webhook: '',         // POSTed {match, player, action, reason, enforce} for kick, restrict, ban
  discord_webhook: '',         // verdict and roster alerts, Portuguese by default
  locale: 'pt',
  tournament: { enabled: false, rosters: {}, lock_roster: true, forfeit_on_ban: false },
};

const TEXT = {
  pt: { verdict: (m, p, a, r) => `Valkyr: partida ${m}, jogador ${p}, acao ${a}. ${r || ''}`, roster: (m, p) => `Valkyr: jogador ${p} fora da lista da partida ${m}.`, end: (m) => `Valkyr: partida ${m} encerrada.` },
  en: { verdict: (m, p, a, r) => `Valkyr: match ${m}, player ${p}, action ${a}. ${r || ''}`, roster: (m, p) => `Valkyr: player ${p} is not on the roster of match ${m}.`, end: (m) => `Valkyr: match ${m} ended.` },
  es: { verdict: (m, p, a, r) => `Valkyr: partida ${m}, jugador ${p}, accion ${a}. ${r || ''}`, roster: (m, p) => `Valkyr: el jugador ${p} no esta en la lista de la partida ${m}.`, end: (m) => `Valkyr: partida ${m} terminada.` },
  ja: { verdict: (m, p, a, r) => `Valkyr: match ${m}, player ${p}, action ${a}. ${r || ''}`, roster: (m, p) => `Valkyr: player ${p} is not on the roster of match ${m}.`, end: (m) => `Valkyr: match ${m} ended.` },
};

function merge(a, b) {
  const o = Object.assign({}, a);
  for (const k of Object.keys(b || {})) o[k] = (a[k] && typeof a[k] === 'object' && !Array.isArray(a[k])) ? merge(a[k], b[k]) : b[k];
  return o;
}

function pid(v) {
  const s = String(v);
  return /^\d+$/.test(s) ? BigInt(s) : fnv1a64(s);
}

function postJson(url, body, headers, fetchImpl) {
  if (fetchImpl) return fetchImpl(url, body, headers);
  return new Promise((resolve) => {
    const u = new URL(url);
    const lib = u.protocol === 'https:' ? https : http;
    const data = Buffer.from(JSON.stringify(body));
    const req = lib.request(u, { method: 'POST', timeout: 5000, headers: Object.assign({ 'Content-Type': 'application/json', 'Content-Length': data.length }, headers || {}) }, (res) => { res.resume(); res.on('end', () => resolve(res.statusCode)); });
    req.on('timeout', () => req.destroy());
    req.on('error', () => resolve(0));
    req.end(data);
  });
}

function createAdapter(userCfg, deps) {
  const cfg = merge(DEFAULTS, userCfg || {});
  deps = deps || {};
  const L = TEXT[cfg.locale] || TEXT.en;
  const matches = new Map();
  const sent = deps.post || ((url, body, headers) => postJson(url, body, headers, deps.fetch));

  function alert(text) {
    if (cfg.discord_webhook) sent(cfg.discord_webhook, { content: text.slice(0, 1900) });
  }

  function matchFor(id) {
    let m = matches.get(id);
    if (m) return m;
    const v = cfg.valkyr;
    const make = deps.makeClient || ((opts) => new ValkyrClient(opts));
    const client = make({
      baseUrl: v.base_url, apiKey: v.api_key, signingSecret: v.signing_secret, matchId: id, minAction: v.min_action,
      enforce: v.enforce, frameHz: v.frame_hz, transport: deps.transport,
      onVerdict: (vd, ctx) => {
        const player = String(vd.player);
        alert(L.verdict(id, player, vd.action, vd.reason));
        if (cfg.actions_webhook && ['kick', 'restrict', 'ban'].includes(vd.action)) {
          sent(cfg.actions_webhook, { match: id, player, action: vd.action, reason: vd.reason || '', enforce: !!ctx.enforce });
        }
        if (cfg.tournament.enabled && cfg.tournament.forfeit_on_ban && vd.action === 'ban') m.forfeits.add(player);
      },
    });
    if (client.start) client.start();
    m = { client, forfeits: new Set(), joined: new Set(), ended: false };
    matches.set(id, m);
    return m;
  }

  function handle(matchId, e) {
    if (!matchId || !e || typeof e !== 'object') return { status: 400, error: 'bad request' };
    const m = matchFor(matchId);
    if (m.ended) return { status: 409, error: 'match ended' };
    const c = m.client;
    const pos = e.pos || { x: e.x || 0, y: e.y || 0, z: e.z || 0 };
    switch (e.type) {
      case 'join': {
        const key = String(e.player);
        m.joined.add(key);
        const roster = cfg.tournament.enabled && cfg.tournament.rosters[matchId];
        if (roster && cfg.tournament.lock_roster && !roster.map(String).includes(key)) alert(L.roster(matchId, key));
        c.spawn(pid(e.player), pos, e.team || 0);
        break;
      }
      case 'leave': break;
      case 'position': c.frame(pid(e.player), pos, e.yaw || 0, e.pitch || 0, e.on_ground !== false, !!e.jump); break;
      case 'shot': c.shot(pid(e.player), { weapon: e.weapon, yaw: e.yaw, pitch: e.pitch, target: e.target === undefined ? undefined : pid(e.target), bone: e.bone, latencyMs: e.latency_ms }); break;
      case 'kill': c.counter(pid(e.player), 'kills', ''); break;
      case 'death': c.counter(pid(e.player), 'deaths', ''); break;
      case 'chat': c.chat(pid(e.player), Number(e.length || 0)); break;
      case 'economy': c.economy(pid(e.player), String(e.resource || 'money'), Number(e.delta || 0), Number(e.balance || 0), String(e.reason || '')); break;
      case 'ping': c.ping(pid(e.player), Number(e.ping_ms || 0), Number(e.loss_pct || 0)); break;
      case 'end':
        m.ended = true;
        if (c.endMatch) c.endMatch();
        alert(L.end(matchId));
        break;
      default: return { status: 400, error: 'unknown type ' + e.type };
    }
    return { status: 202 };
  }

  function handler(req, res) {
    const chunks = [];
    let size = 0;
    req.on('data', (d) => { size += d.length; if (size > 1 << 20) req.destroy(); else chunks.push(d); });
    req.on('end', () => {
      const raw = Buffer.concat(chunks).toString('utf8');
      const reply = (r) => { res.statusCode = r.status; res.setHeader('Content-Type', 'application/json'); res.end(JSON.stringify(r.error ? { error: r.error } : { ok: true })); };
      if (req.method === 'GET' && req.url === '/health') return reply({ status: 200 });
      const mm = /^\/hook\/([A-Za-z0-9_.-]{1,64})$/.exec(req.url || '');
      if (req.method !== 'POST' || !mm) return reply({ status: 404, error: 'not found' });
      if (cfg.hook_secret && !verifySignature(cfg.hook_secret, req.headers['x-league-signature'] || '', raw, Date.now(), 300000)) return reply({ status: 401, error: 'bad signature' });
      let body;
      try { body = JSON.parse(raw); } catch (_) { return reply({ status: 400, error: 'bad json' }); }
      const events = Array.isArray(body.events) ? body.events : [body];
      let last = { status: 202 };
      for (const ev of events.slice(0, 200)) { last = handle(mm[1], ev); if (last.status >= 400) break; }
      reply(last);
    });
  }

  return { cfg, matches, handle, handler, alert };
}

function main() {
  const file = process.argv[2] || 'league.json';
  const user = fs.existsSync(file) ? JSON.parse(fs.readFileSync(file, 'utf8')) : {};
  const a = createAdapter(user);
  http.createServer(a.handler).listen(a.cfg.listen.port, a.cfg.listen.host, () => console.log(`league adapter on ${a.cfg.listen.host}:${a.cfg.listen.port}`));
}

if (require.main === module) main();
module.exports = { createAdapter, DEFAULTS };
