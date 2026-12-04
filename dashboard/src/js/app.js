/* The application store: routing, session, data loading for demo and live
   mode, and every action the screens trigger. Views read it as $store.app. */
(function () {
  'use strict';
  var VK = window.VK;
  var t = VK.t;
  var S = null; // the reactive store, set on start
  var demo = null; // VK.Demo instance in demo mode
  var api = null; // VK.Api instance in live mode
  var timers = [];

  var ROUTES = ['overview', 'matches', 'player', 'review', 'rules', 'tiers', 'integrations', 'webhooks', 'bans', 'team', 'settings'];
  var LANGS = ['en', 'pt', 'es', 'ja'];

  // Role model of the dashboard (owner > admin > moderator > reviewer > viewer).
  var ROLE_PERMS = {
    owner: ['view', 'review', 'act', 'ban', 'configure', 'keys', 'team', 'billing', 'export', 'privacy'],
    admin: ['view', 'review', 'act', 'ban', 'configure', 'keys', 'team', 'export', 'privacy'],
    moderator: ['view', 'review', 'act', 'ban', 'export'],
    reviewer: ['view', 'review'],
    viewer: ['view']
  };
  VK.ROLE_PERMS = ROLE_PERMS;

  function query() {
    var q = {};
    (window.location.search || '').replace(/^\?/, '').split('&').forEach(function (kv) {
      if (!kv) return;
      var p = kv.split('=');
      q[decodeURIComponent(p[0])] = decodeURIComponent(p[1] || '1');
    });
    return q;
  }

  function parseHash() {
    var h = (window.location.hash || '').replace(/^#\/?/, '');
    var parts = h.split('/').filter(Boolean);
    var route = ROUTES.indexOf(parts[0]) >= 0 ? parts[0] : 'overview';
    return { route: route, arg: parts[1] || '' };
  }

  function toast(msg, kind) {
    var id = Date.now() + Math.random();
    S.toasts = S.toasts.concat([{ id: id, msg: msg, kind: kind || '' }]);
    setTimeout(function () { S.toasts = S.toasts.filter(function (x) { return x.id !== id; }); }, 4200);
  }

  function audit(action, target, detail) {
    var e = { at_ms: Date.now(), actor: S.user.name, action: action, target: target, detail: detail || '' };
    if (demo) demo.audit.unshift(e);
    S.team.audit = [e].concat(S.team.audit).slice(0, 300);
  }

  function missing(err) {
    return err && err.missing ? err.path : null;
  }

  // Snapshots copied out of the simulation so the store sees new objects.
  function snapMatch(m) {
    return {
      id: m.id, game: m.game, mode: m.mode, map: m.map, region: m.region, started_ms: m.started_ms, round: m.round, score: m.score.slice(), server: m.server, events_s: m.events_s,
      players: m.players.map(function (p) { return { id: p.id, name: p.name, team: p.team, x: p.x, y: p.y, yaw: p.yaw, alive: p.alive, kills: p.kills, deaths: p.deaths, susp: p.susp, trust: p.trust, flags: p.flags.slice(), ping: p.ping, hs: p.hs }; }),
      shots: m.shots.map(function (s) { return { x1: s.x1, y1: s.y1, x2: s.x2, y2: s.y2 }; }),
      log: m.log.slice(0, 12)
    };
  }
  function matchSummary(m) {
    var peak = m.players.reduce(function (a, p) { return p.susp > a.susp ? p : a; }, m.players[0]);
    return { id: m.id, game: m.game, mode: m.mode, map: m.map, region: m.region, started_ms: m.started_ms, score: m.score.slice(), players: m.players.length, peak: peak.susp, peakName: peak.name, sus: m.players.filter(function (p) { return p.susp >= 0.7; }).length };
  }

  function trustHist(players) {
    var b = [];
    for (var i = 0; i < 20; i++) b.push(0);
    players.forEach(function (p) { b[Math.min(19, Math.floor(p.trust / 5))]++; });
    return b.map(function (v, i) {
      var lo = i * 5;
      return { label: String(lo), v: v, color: VK.trustBand(lo + 2.5), tip: '<b>' + VK.num(v) + '</b> ' + t('ov.trustRange', { lo: lo, hi: lo + 5 }) };
    });
  }

  // Demo loaders ------------------------------------------------------------------
  function demoOverview() {
    var d = demo;
    var online = d.online[d.online.length - 1].v;
    var dpmNow = d.dpm[d.dpm.length - 1].v;
    var dpmPrev = d.dpm[d.dpm.length - 2].v;
    var actions24 = d.bans.filter(function (b) { return Date.now() - b.at_ms < 86400000; }).length + 212;
    var avgTrust = d.players.reduce(function (s, p) { return s + p.trust; }, 0) / d.players.length;
    S.ov.kpi = {
      players: online, playersDelta: (online - d.online[d.online.length - 5].v) / d.online[d.online.length - 5].v,
      matches: 1284 + d.matches.length * 3 + Math.round(Math.sin(Date.now() / 60000) * 12), matchesDelta: 0.042,
      dpm: dpmNow, dpmDelta: (dpmNow - dpmPrev) / Math.max(1, dpmPrev),
      actions: actions24, actionsDelta: -0.081,
      trust: avgTrust
    };
    S.ov.online = d.online.map(function (p) { return { t: p.t, v: p.v }; });
    S.ov.dpm = d.dpm.map(function (p) { return { t: p.t, v: p.v }; });
    S.ov.vpm = d.vpm.map(function (p) { return { t: p.t, v: p.v }; });
    S.ov.spark = { players: d.online.slice(-24).map(function (p) { return p.v; }), dpm: d.dpm.slice(-24).map(function (p) { return p.v; }) };
    S.ov.hist = trustHist(d.players);
    S.ov.signals = d.signals.slice(0, 8).map(function (s) { return { rule: s.rule, cat: s.cat, count: s.count, trend: s.trend, confirmed: s.confirmed }; });
    S.ov.alerts = d.alerts.slice(0, 9).map(function (a) { return Object.assign({}, a); });
    var games = {};
    d.players.forEach(function (p) { games[p.game] = (games[p.game] || 0) + 1; });
    S.ov.games = VK.GAMES.map(function (g) { return { id: g.id, name: g.name, color: g.color, players: Math.round(online * g.share), matches: Math.round(1300 * g.share) }; });
    S.ov.health = {
      version: '0.1.1', uptime: 14 * 86400 + 7 * 3600, p50: 1.4 + Math.random() * 0.3, p95: 6.2 + Math.random() * 1.5, events: 41200 + Math.round(Math.random() * 3000),
      ok: 0.9993, webhook: 0.986, queue: 3 + Math.round(Math.random() * 4), sessions: 18240 + Math.round(Math.random() * 90), servers: d.servers.filter(function (s) { return s.status !== 'offline'; }).length, serversTotal: d.servers.length,
      cpu: 0.31 + Math.random() * 0.06, mem: 0.48
    };
    S.ov.missing = '';
  }

  function demoMatches() {
    S.live.list = demo.matches.map(matchSummary);
    if (!S.live.sel || !demo.matches.some(function (m) { return m.id === S.live.sel; })) S.live.sel = demo.matches[0].id;
    var m = demo.matches.find(function (x) { return x.id === S.live.sel; });
    S.live.match = snapMatch(m);
    if (!S.live.focus || !m.players.some(function (p) { return p.id === S.live.focus; })) {
      var top = m.players.reduce(function (a, p) { return p.susp > a.susp ? p : a; }, m.players[0]);
      S.live.focus = top.id;
    }
  }

  function demoPlayer(id) {
    var pr = demo.profile(Number(id));
    if (!pr) { S.prof.data = null; S.prof.error = t('player.notFound'); return; }
    var p = pr.player;
    var bans = demo.bans.filter(function (b) { return b.player === p.id; }).slice(0, 5);
    S.prof.data = {
      id: p.id, name: p.name, game: p.game, region: p.region, platform: p.platform, created_ms: p.created_ms, last_seen_ms: p.last_seen_ms, matches: p.matches, online: p.online,
      report: JSON.parse(JSON.stringify(pr.report)), history: pr.history.slice(), aim: pr.aim.slice(), flags: pr.flags.slice(0, 12), linked: pr.linked.map(function (l) { return Object.assign({}, l); }),
      replays: pr.replays.map(function (r) { return { id: r.id, match: r.match, map: r.map, at_ms: r.at_ms, dur_ms: r.dur_ms, rule: r.rule }; }),
      events: pr.events.slice(), features: pr.features.slice(), bans: bans.map(function (b) { return Object.assign({}, b); }), status: bans.some(function (b) { return b.status === 'active' && (b.action === 'ban' || b.action === 'restrict'); }) ? 'restricted' : 'active'
    };
    S.prof.error = '';
    S.prof.missing = '';
    S.prof.replayIdx = 0;
    loadReplay(0);
  }

  function loadReplay(i) {
    stopPlay();
    var d = S.prof.data;
    if (!d || !d.replays.length || !demo) { S.prof.frames = []; return; }
    var pr = demo.profile(d.id);
    var rep = pr.replays[i] || pr.replays[0];
    S.prof.replayIdx = i;
    S.prof.frames = demo.replay(rep).map(function (f) { return Object.assign({}, f); });
    S.prof.t = rep.cheat ? 1180 : 2000;
  }

  function demoReview() {
    S.review.cases = demo.cases.map(function (c) { return JSON.parse(JSON.stringify(c)); });
    S.review.jurors = demo.jurors.map(function (j) { return Object.assign({}, j); });
    if (!S.review.sel) S.review.sel = S.review.cases[0].id;
    loadCase(S.review.sel);
  }

  function loadCase(id) {
    stopPlay();
    S.review.sel = id;
    S.review.choice = '';
    S.review.note = '';
    var c = S.review.cases.find(function (x) { return x.id === id; });
    if (!c) return;
    if (demo) {
      var pr = demo.profile(c.suspect);
      S.review.evidence = { report: JSON.parse(JSON.stringify(pr.report)), flags: pr.flags.slice(0, 6), features: pr.features.slice(0, 5), prior: 0.02 };
      var rep = pr.replays[0];
      S.review.frames = rep ? demo.replay(rep).map(function (f) { return Object.assign({}, f); }) : [];
      S.review.t = 1180;
    }
  }

  function demoRules() {
    var key = S.rules.game + ':' + S.rules.mode;
    var conf = demo.rulesByMode[key];
    S.rules.conf = JSON.parse(JSON.stringify(conf));
    S.rules.policy = JSON.parse(JSON.stringify(demo.policyByMode[key]));
    S.rules.saved = JSON.stringify({ c: S.rules.conf, p: S.rules.policy });
    S.rules.aim = demo.aimDist;
    S.rules.missing = '';
  }

  function demoRest() {
    S.integ.servers = demo.servers.map(function (s) { return Object.assign({}, s); });
    S.integ.keys = demo.keys.map(function (k) { return Object.assign({}, k); });
    S.hooks.list = demo.webhooks.map(function (w) { return JSON.parse(JSON.stringify(w)); });
    S.hooks.deliveries = demo.deliveries.map(function (d) { return Object.assign({}, d); });
    S.bans.list = demo.bans.map(function (b) { return Object.assign({}, b); });
    S.bans.appeals = demo.appeals.map(function (a) { return Object.assign({}, a); });
    S.team.members = demo.team.map(function (m) { return Object.assign({}, m); });
    S.team.keys = S.integ.keys;
    S.team.audit = demo.audit.slice(0, 200).map(function (a) { return Object.assign({}, a); });
    S.settings = JSON.parse(JSON.stringify(demo.settings));
    S.settingsSaved = JSON.stringify(S.settings);
    S.tiersConf = VK.GAMES.map(function (g) { return { id: g.id, server: g.tiers.server, client: g.tiers.client, kernel: g.tiers.kernel }; });
  }

  // Live loaders ----------------------------------------------------------------------
  var liveCursor = 0;
  var prevFlags = null;
  function liveOverview() {
    Promise.all([api.health(), api.metrics().catch(function () { return ''; })]).then(function (res) {
      var h = res[0];
      var m = VK.parseMetrics(res[1]);
      var sum = function (name) { return (m[name] || []).reduce(function (s, x) { return s + x.value; }, 0); };
      var flags = sum('valkyr_flags_total');
      var now = Date.now();
      var dpm = prevFlags ? Math.max(0, ((flags - prevFlags.v) / Math.max(1, now - prevFlags.t)) * 60000) : 0;
      prevFlags = { v: flags, t: now };
      S.ov.dpm = S.ov.dpm.concat([{ t: now, v: Math.round(dpm) }]).slice(-60);
      var verdicts = {};
      (m.valkyr_verdicts_total || []).forEach(function (x) { verdicts[x.labels.action] = x.value; });
      var acted = ['kick', 'restrict', 'ban', 'shadow_queue'].reduce(function (s, k) { return s + (verdicts[k] || 0); }, 0);
      S.ov.kpi = { players: m.valkyr_sessions_active ? m.valkyr_sessions_active[0].value : h.players, playersDelta: 0, matches: h.matches, matchesDelta: 0, dpm: Math.round(dpm), dpmDelta: 0, actions: acted, actionsDelta: 0, trust: null };
      S.ov.signals = (m.valkyr_flags_total || []).map(function (x) { var r = VK.RULE[x.labels.rule]; return { rule: x.labels.rule, cat: r ? r.cat : 'custom', count: x.value, trend: 0, confirmed: null }; })
        .sort(function (a, b) { return b.count - a.count; }).slice(0, 8);
      var http = m.valkyr_http_responses_total || [];
      var total = http.reduce(function (s, x) { return s + x.value; }, 0);
      var ok = http.filter(function (x) { return /^[23]/.test(x.labels.code); }).reduce(function (s, x) { return s + x.value; }, 0);
      var wh = {};
      (m.valkyr_webhook_deliveries_total || []).forEach(function (x) { wh[x.labels.status] = x.value; });
      var whTotal = (wh.ok || 0) + (wh.failed || 0) + (wh.dropped || 0);
      S.ov.health = { version: h.version, uptime: null, p50: VK.histQuantile(m.valkyr_ingest_seconds_bucket, 0.5) * 1000, p95: VK.histQuantile(m.valkyr_ingest_seconds_bucket, 0.95) * 1000, events: sum('valkyr_events_total'), ok: total ? ok / total : 1, webhook: whTotal ? (wh.ok || 0) / whTotal : 1, queue: null, sessions: m.valkyr_sessions_active ? m.valkyr_sessions_active[0].value : 0, servers: null, serversTotal: null };
      S.conn.status = 'ok';
      S.conn.version = h.version;
    }).catch(function (e) { S.conn.status = 'error'; S.conn.error = e.message; });
    api.actions(liveCursor, 50).then(function (r) {
      liveCursor = r.cursor;
      var fresh = r.actions.reverse().map(function (a) { return { id: 'ac' + a.id, at_ms: a.at_ms, kind: 'action', action: a.action, player: a.player, name: String(a.player), game: '', rule: (a.reason.match(/\(([^,)]+)/) || [])[1] || '', p: Number((a.reason.match(/probability ([\d.]+)/) || [])[1] || 0) }; });
      S.ov.alerts = fresh.concat(S.ov.alerts).slice(0, 9);
    }).catch(function () { /* key without ingest role */ });
    api.need('GET', '/v1/stats/trust-histogram').then(function (r) { S.ov.hist = r.buckets; }).catch(function (e) { S.ov.missing = missing(e) || ''; });
    api.need('GET', '/v1/stats/online?window=24h').then(function (r) { S.ov.online = r.points; }).catch(function () { /* listed in API-NEEDS */ });
  }

  function livePlayer(id) {
    S.prof.data = null;
    S.prof.error = '';
    Promise.all([api.trust(id), api.verdicts(id, 50), api.evidence(id)]).then(function (res) {
      var rep = res[0];
      var ev = res[2];
      S.prof.data = {
        id: Number(id), name: String(id), game: '', region: '', platform: '', created_ms: null, last_seen_ms: null, matches: null, online: false,
        report: rep, history: res[1].verdicts.slice().reverse().map(function (v) { return { t: v.server_time_ms, v: v.trust }; }), aim: [], flags: ev.flags.slice(0, 12), linked: [], replays: [], events: res[1].verdicts.slice(0, 10).map(function (v) { return { at_ms: v.server_time_ms, kind: 'verdict', actor: 'system', text: 'verdict', action: v.action }; }),
        features: [], bans: [], status: 'active', replayRef: ev.replay_ref
      };
      S.prof.frames = [];
      S.prof.missing = '/v1/players/{player}/profile';
    }).catch(function (e) { S.prof.error = e.message; });
  }

  function liveReview() {
    api.cases(S.review.juror || '').then(function (r) {
      S.review.cases = r.cases.map(function (c) { return { id: c.id, suspect: c.suspect, name: String(c.suspect), game: '', opened_ms: c.opened_ms, status: c.status, voted: c.voted, rules: [], probability: null, votes: null, jurors: null, min_votes: null, priority: 'medium' }; });
      if (S.review.cases.length) liveCase(S.review.cases[0].id);
    }).catch(function (e) { S.review.error = e.message; });
    api.collusion().then(function (r) { S.review.collusion = r.pairs; }).catch(function () { /* admin only */ });
  }
  function liveCase(id) {
    S.review.sel = id;
    S.review.choice = '';
    api.caseDetail(id, S.review.juror || '').then(function (d) {
      var c = S.review.cases.find(function (x) { return x.id === id; });
      if (c) { c.probability = d.evidence.report.probability; c.rules = d.evidence.report.rules.map(function (r) { return r[0]; }); }
      S.review.evidence = { report: d.evidence.report, flags: d.evidence.flags.slice(0, 6), features: [], prior: d.evidence.prior };
      S.review.frames = [];
    }).catch(function (e) { toast(e.message, 'bad'); });
  }

  function liveRest() {
    api.audit(200).then(function (r) { S.team.audit = r.entries; }).catch(function (e) { S.team.auditMissing = e.message; });
    var miss = function (slot, path) { return function (e) { S[slot].missing = missing(e) || e.message || path; }; };
    api.need('GET', '/v1/matches/live').then(function (r) { S.live.list = r.matches; }).catch(miss('live', '/v1/matches/live'));
    api.need('GET', '/v1/config/rules?game=' + S.rules.game + '&mode=' + S.rules.mode).then(function (r) { S.rules.conf = r.rules; S.rules.policy = r.policy; }).catch(miss('rules', '/v1/config/rules'));
    api.need('GET', '/v1/integrations/servers').then(function (r) { S.integ.servers = r.servers; }).catch(miss('integ', '/v1/integrations/servers'));
    api.need('GET', '/v1/webhooks').then(function (r) { S.hooks.list = r.webhooks; }).catch(miss('hooks', '/v1/webhooks'));
    api.need('GET', '/v1/bans?limit=200').then(function (r) { S.bans.list = r.bans; }).catch(miss('bans', '/v1/bans'));
    api.need('GET', '/v1/team').then(function (r) { S.team.members = r.members; }).catch(miss('team', '/v1/team'));
    api.need('GET', '/v1/settings').then(function (r) { S.settings = r; }).catch(function () { /* keep defaults */ });
  }

  // Loading per route ------------------------------------------------------------------
  function load(route, arg) {
    if (route === 'overview') demo ? demoOverview() : liveOverview();
    if (route === 'matches') { if (arg) S.live.sel = arg; if (demo) demoMatches(); }
    if (route === 'player' && demo && (arg === 'featured' || !arg)) { arg = String(demo.players[3].id); history.replaceState(null, '', '#/player/' + arg); }
    if (route === 'player') { if (arg) { S.prof.id = arg; S.prof.tab = 'overview'; demo ? demoPlayer(arg) : livePlayer(arg); } }
    if (route === 'review') { demo ? demoReview() : liveReview(); }
    if (route === 'rules') { if (demo) demoRules(); }
  }

  function onHash() {
    if (S.stage !== 'app') return;
    var h = parseHash();
    S.route = h.route;
    S.arg = h.arg;
    S.navOpen = false;
    stopPlay();
    load(h.route, h.arg);
    var main = document.getElementById('main');
    if (main && S.ready) { main.focus({ preventScroll: true }); window.scrollTo({ top: 0, behavior: VK.reducedMotion() ? 'auto' : 'smooth' }); }
    document.title = t('nav.' + h.route) + ' | Valkyr';
  }

  function startLoops() {
    timers.forEach(clearInterval);
    timers = [];
    if (demo) {
      timers.push(setInterval(function () {
        demo.tick(1);
        S.now = Date.now();
        if (S.route === 'matches') demoMatches();
        if (S.route === 'overview' && (S.now / 1000 | 0) % 3 === 0) demoOverview();
      }, 1000));
    } else {
      timers.push(setInterval(function () { S.now = Date.now(); if (S.route === 'overview') liveOverview(); }, 5000));
    }
  }

  var raf = 0;
  function stopPlay() {
    if (raf) cancelAnimationFrame(raf);
    raf = 0;
    if (S) { S.prof.playing = false; S.review.playing = false; }
  }
  function play(slot) {
    stopPlay();
    var o = S[slot];
    if (!o.frames || !o.frames.length) return;
    var end = o.frames[o.frames.length - 1].t;
    if (o.t >= end) o.t = 0;
    o.playing = true;
    var last = performance.now();
    var step = function (now) {
      var dt = (now - last) * (o.speed || 0.5);
      last = now;
      o.t = Math.min(end, o.t + dt);
      if (o.t >= end) { o.playing = false; raf = 0; return; }
      raf = requestAnimationFrame(step);
    };
    raf = requestAnimationFrame(step);
  }

  // Store definition ------------------------------------------------------------------------
  function definition(q) {
    var savedLang = VK.store.get('vk.lang', '');
    var nav = (navigator.language || 'en').slice(0, 2);
    var lang = LANGS.indexOf(q.lang) >= 0 ? q.lang : LANGS.indexOf(savedLang) >= 0 ? savedLang : LANGS.indexOf(nav) >= 0 ? nav : 'en';
    var sysDark = !window.matchMedia || window.matchMedia('(prefers-color-scheme: dark)').matches;
    var theme = q.theme === 'light' || q.theme === 'dark' ? q.theme : VK.store.get('vk.theme', '') || (sysDark ? 'dark' : 'light');
    return {
      ready: false,
      lang: lang,
      langs: LANGS,
      theme: theme,
      stage: 'login',
      mode: '',
      user: { name: 'Mara Quill', email: 'mara.quill@northgate.example', role: 'owner' },
      conn: { base: VK.store.sget('vk.base', ''), key: VK.store.sget('vk.key', ''), status: 'idle', error: '', version: '', busy: false },
      login: { method: '', code: '', error: '', busy: false, remember: true, email: '', preview: false },
      probe: { state: 'idle', url: '', version: '' },
      route: 'overview',
      arg: '',
      navOpen: false,
      now: Date.now(),
      search: '',
      results: [],
      dialog: null,
      toasts: [],
      games: VK.GAMES.map(function (g) { return { id: g.id, name: g.name, color: g.color, icon: g.icon, modes: g.modes.slice() }; }),
      ov: { kpi: {}, online: [], dpm: [], vpm: [], spark: { players: [], dpm: [] }, hist: [], signals: [], alerts: [], games: [], health: {}, range: '24h', missing: '' },
      live: { list: [], sel: '', match: null, focus: 0, missing: '', follow: true },
      prof: { id: '', data: null, error: '', missing: '', tab: 'overview', replayIdx: 0, frames: [], t: 0, playing: false, speed: 0.5, reveal: false },
      review: { cases: [], sel: 0, choice: '', note: '', evidence: null, frames: [], t: 0, playing: false, speed: 0.5, jurors: [], filter: 'open', juror: '', collusion: [], error: '', blind: false, session: { voted: 0, agreed: 0 } },
      rules: { game: 'ironfall', mode: 'competitive', cat: 'all', conf: {}, policy: {}, aim: null, saved: '', missing: '', focus: 'aim.snap' },
      tiersGame: 'ironfall',
      tiersConf: [],
      integ: { servers: [], keys: [], q: '', game: 'all', missing: '', wizard: { open: false, game: 'ironfall', step: 0, plugin: 'c-abi', keyName: 'ironfall-ingest', key: '', test: '', region: 'eu-west' } },
      hooks: { list: [], deliveries: [], sel: 'wh1', testing: '', missing: '', filter: 'all', edit: null, rules: [
        { id: 'spike', icon: 'trending-up', color: 'red', on: true, thr: 3, min: 1.5, max: 10, step: 0.5, unit: 'x', to: 'wh2' },
        { id: 'server', icon: 'server', color: 'orange', on: true, thr: 40, min: 10, max: 200, step: 5, unit: 'ms', to: 'wh2' },
        { id: 'webhook', icon: 'send', color: 'gold', on: true, thr: 5, min: 1, max: 25, step: 1, unit: '%', to: 'wh1' },
        { id: 'queue', icon: 'inbox', color: 'violet', on: false, thr: 20, min: 5, max: 100, step: 5, unit: 'cases', to: 'wh1' }
      ] },
      bans: { list: [], appeals: [], q: '', status: 'all', action: 'all', game: 'all', sel: [], tab: 'bans', page: 0, missing: '', appealSel: 'ap300' },
      team: { tab: 'members', members: [], keys: [], audit: [], q: '', auditQ: '', preview: 'owner', missing: '', auditMissing: '', require2fa: true },
      settings: { retention: { telemetry: 30, evidence: 365, replays: 14, audit: 730, verdicts: 180 }, privacy: { pseudonymize: true, hash_ip: true, linked_visibility: 'admin', redact_names: false, consent_banner: true }, export: { format: 'json' } },
      settingsSaved: '',

      // Helpers usable from templates.
      t: VK.t,
      fmt: { num: VK.num, pct: VK.pct, compact: VK.compact, smallPct: VK.smallPct, oneIn: VK.oneIn, date: VK.date, time: VK.time, ago: VK.ago, ms: VK.ms, dur: VK.dur, initials: VK.initials, hue: VK.hue, mask: VK.mask },

      can: function (perm) { return (ROLE_PERMS[S.user.role] || []).indexOf(perm) >= 0; },
      go: function (route, arg) { window.location.hash = '#/' + route + (arg ? '/' + arg : ''); },
      openPlayer: function (id) { S.dialog = null; S.search = ''; S.results = []; window.location.hash = '#/player/' + id; },
      setTheme: function (th) { S.theme = th; },
      toggleTheme: function () { S.theme = S.theme === 'dark' ? 'light' : 'dark'; },
      closeDialog: function () { S.dialog = null; },
      resetRole: function () { S.user.role = 'owner'; S.team.preview = 'owner'; S.dialog = null; },
      toast: toast,
      gameName: function (id) { var g = VK.GAMES.find(function (x) { return x.id === id; }); return g ? g.name : id; },
      gameColor: function (id) { var g = VK.GAMES.find(function (x) { return x.id === id; }); return g ? g.color : 'steel'; },
      ruleIcon: function (id) { var r = VK.RULE[id]; return r ? r.icon : 'puzzle'; },
      ruleCat: function (id) { var r = VK.RULE[id]; return r ? r.cat : 'custom'; },
      catColor: function (cat) { return VK.CAT_COLOR[cat] || 'steel'; },
      catIcon: function (cat) { return VK.CAT_ICON[cat] || 'puzzle'; },
      ruleDesc: function (id) { return VK.has('rule.' + id) ? t('rule.' + id) : t('rule.custom'); },
      trustBand: VK.trustBand,
      bandVar: VK.colorVar,
      actionLabel: function (a) { return t('action.' + a); },
      ago: function (ms) { void S.now; return VK.ago(ms, S.now); },

      // Session --------------------------------------------------------------------
      startDemo: function () {
        S.mode = 'demo';
        demo = new VK.Demo(7420);
        api = null;
        S.conn.status = 'ok';
        S.conn.version = '0.1.1';
        demoRest();
        S.stage = 'app';
        startLoops();
        onHash();
      },
      // Looks for a valkyr-server: the typed URL, or the origin that serves this page.
      probeServer: function () {
        var base = String(S.conn.base || '').trim().replace(/\/+$/, '');
        var origin = /^https?:/.test(window.location.protocol) ? window.location.origin : '';
        if (!base && !origin) { S.probe.state = 'none'; S.probe.url = t('probe.noOrigin'); return; }
        S.probe.state = 'checking';
        S.probe.url = base || origin;
        var ctl = window.AbortController ? new AbortController() : null;
        var timer = setTimeout(function () { if (ctl) ctl.abort(); }, 3500);
        window.fetch((base || origin) + '/v1/health', { cache: 'no-store', credentials: 'omit', signal: ctl ? ctl.signal : undefined }).then(function (r) {
          return r.ok ? r.json() : Promise.reject(new Error('HTTP ' + r.status));
        }).then(function (h) {
          if (!h || h.status !== 'ok' || !h.version) throw new Error('not valkyr');
          S.probe.state = 'found';
          S.probe.version = h.version;
        }).catch(function () {
          S.probe.state = 'none';
        }).then(function () { clearTimeout(timer); });
      },
      sso: function () {
        // Single sign on needs GET /v1/auth/providers (API-NEEDS.md).
        var base = String(S.conn.base || '').trim().replace(/\/+$/, '');
        S.login.busy = true;
        S.login.method = 'sso';
        S.conn.error = '';
        new VK.Api(base, '').call('GET', '/v1/auth/providers').then(function (r) {
          var p = r && r.providers && r.providers[0];
          if (p && p.start_url) window.location.href = base + p.start_url;
          else throw new VK.ApiError(404, 'not_found', '', '/v1/auth/providers');
        }).catch(function (e) {
          S.conn.error = e.missing || e.status === 401 ? t('common.needsEndpoint', { path: 'GET /v1/auth/providers' }) : e.message;
        }).then(function () { S.login.busy = false; });
      },
      verify2fa: function () {
        if (!/^\d{6}$/.test(S.login.code)) { S.login.error = t('login.codeInvalid'); return; }
        if (S.login.preview) { S.startDemo(); return; }
        var base = String(S.conn.base || '').trim().replace(/\/+$/, '');
        S.login.busy = true;
        new VK.Api(base, '').call('POST', '/v1/auth/mfa', { code: S.login.code, remember: S.login.remember }).then(function () {
          S.connect();
        }).catch(function (e) {
          S.login.error = e.missing ? t('common.needsEndpoint', { path: 'POST /v1/auth/mfa' }) : e.message;
        }).then(function () { S.login.busy = false; });
      },
      connect: function () {
        var base = String(S.conn.base || '').trim();
        var key = String(S.conn.key || '').trim();
        if (!key) { S.conn.error = t('login.keyRequired'); return; }
        S.conn.busy = true;
        S.conn.error = '';
        var client = new VK.Api(base, key);
        client.health().then(function (h) {
          return client.audit(1).then(function () { return h; }, function (e) { if (e.status === 403) throw new VK.ApiError(403, 'forbidden', t('login.needAdmin'), ''); throw e; });
        }).then(function (h) {
          api = client;
          demo = null;
          VK.store.sset('vk.base', base);
          VK.store.sset('vk.key', key);
          S.mode = 'live';
          S.conn.status = 'ok';
          S.conn.version = h.version;
          S.user = { name: 'operator', email: '', role: 'admin' };
          S.stage = 'app';
          liveRest();
          startLoops();
          onHash();
        }).catch(function (e) {
          S.conn.error = e.message;
        }).then(function () { S.conn.busy = false; });
      },
      signOut: function () {
        timers.forEach(clearInterval);
        timers = [];
        demo = null;
        api = null;
        VK.store.sset('vk.key', null);
        S.conn.key = '';
        S.mode = '';
        S.stage = 'login';
        S.login.code = '';
        S.dialog = null;
        S.probeServer();
      },

      // Search -----------------------------------------------------------------------
      doSearch: function () {
        var q = String(S.search || '').trim().toLowerCase();
        if (!q) { S.results = []; return; }
        if (demo) {
          S.results = demo.players.filter(function (p) { return p.name.toLowerCase().indexOf(q) >= 0 || String(p.id).indexOf(q) === 0; }).slice(0, 6)
            .map(function (p) { return { id: p.id, name: p.name, trust: p.trust, game: p.game, action: p.action }; });
        } else if (/^\d+$/.test(q)) {
          S.results = [{ id: Number(q), name: q, trust: null, game: '', action: '' }];
        }
      },

      // Overview ----------------------------------------------------------------------
      alertText: function (a) {
        if (a.kind === 'system') return t('alert.' + a.sys);
        return t('alert.' + a.kind, { name: a.name, action: t('action.' + a.action), rule: a.rule, p: VK.pct(a.p, 1) });
      },

      // Matches ------------------------------------------------------------------------
      pickMatch: function (id) { S.live.sel = id; S.live.focus = 0; if (demo) demoMatches(); },
      focusPlayer: function (id) { S.live.focus = id; },
      focused: function () { var m = S.live.match; return m ? m.players.find(function (p) { return p.id === S.live.focus; }) : null; },
      teamPlayers: function (team) { var m = S.live.match; return m ? m.players.filter(function (p) { return p.team === team; }).sort(function (a, b) { return b.susp - a.susp; }) : []; },
      mapName: function (k) { return (VK.MAPS[k] || {}).name || k; },

      // Player ------------------------------------------------------------------------------
      setTab: function (tab) { S.prof.tab = tab; },
      pickReplay: function (i) { loadReplay(i); },
      play: function (slot) { if (S[slot].playing) stopPlay(); else play(slot); },
      frameAt: function (slot) { var o = S[slot]; if (!o.frames || !o.frames.length) return null; return o.frames[VK.clamp(Math.round((o.t / 1000) * 30), 0, o.frames.length - 1)]; },
      replayEnd: function (slot) { var o = S[slot]; return o.frames && o.frames.length ? o.frames[o.frames.length - 1].t : 0; },
      replayStats: function (slot) {
        var fr = S[slot].frames || [];
        var shots = fr.filter(function (f) { return f.shot; }).length;
        var snaps = fr.filter(function (f) { return f.snap; }).length;
        var on = fr.filter(function (f) { return f.on; }).length / Math.max(1, fr.length);
        var errs = fr.map(function (f) { return f.err; }).sort(function (a, b) { return a - b; });
        return { shots: shots, snaps: snaps, on: on, median: errs.length ? errs[Math.floor(errs.length / 2)] : 0 };
      },
      seek: function (slot, dir) { var o = S[slot]; o.t = VK.clamp(o.t + dir * 1000 / 30, 0, S.replayEnd(slot)); },
      nextEvent: function (slot) {
        var o = S[slot];
        var next = (o.frames || []).find(function (f) { return (f.snap || f.shot) && f.t > o.t + 40; });
        if (next) o.t = Math.max(0, next.t - 160);
      },
      linkedVisible: function () { return S.can('privacy') || S.settings.privacy.linked_visibility === 'moderator' && S.can('act'); },
      openAction: function (kind) {
        S.dialog = { kind: 'action', action: kind || 'flag', reason: '', duration: kind === 'ban' ? 'perm' : '7d', notify: true, error: '', player: S.prof.data.id, name: S.prof.data.name };
      },
      confirmAction: function () {
        var d = S.dialog;
        if (!d) return;
        if (String(d.reason || '').trim().length < 8) { d.error = t('action.reasonShort'); return; }
        var p = S.prof.data;
        var label = t('action.' + d.action);
        var done = function () {
          var now = Date.now();
          p.events = [{ at_ms: now, kind: d.action, actor: S.user.name, text: 'manual', action: d.action, reason: d.reason, duration: d.duration }].concat(p.events);
          if (d.action === 'unban') { p.status = 'active'; p.bans = p.bans.map(function (b) { return Object.assign({}, b, { status: b.status === 'active' ? 'revoked' : b.status }); }); }
          if (d.action === 'ban' || d.action === 'restrict') p.status = 'restricted';
          if (d.action === 'review' && demo) {
            var c = { id: 1195 + S.review.cases.length, suspect: p.id, name: p.name, game: p.game, opened_ms: now, status: 'open', rules: p.report.rules.map(function (r) { return r[0]; }), probability: p.report.probability, votes: { cheating: 0, clean: 0, unsure: 0 }, jurors: 7, min_votes: 5, voted: false, priority: 'high' };
            demo.cases.unshift(c);
          }
          audit('player.' + d.action, 'player:' + p.id, d.reason + (d.duration && (d.action === 'ban' || d.action === 'restrict' || d.action === 'shadow_queue') ? ' (' + t('dur.' + d.duration) + ')' : ''));
          toast(t('action.done', { action: label, name: p.name }), 'ok');
          S.dialog = null;
        };
        if (api && d.action === 'unban') {
          api.clear(p.id).then(done).catch(function (e) { d.error = e.message; });
        } else if (api && d.action === 'review') {
          api.openCase(p.id).then(done).catch(function (e) { d.error = e.message; });
        } else if (api) {
          api.need('POST', '/v1/players/' + p.id + '/actions', { action: d.action, reason: d.reason, duration: d.duration }).then(done).catch(function (e) { d.error = missing(e) ? t('common.needsEndpoint', { path: 'POST /v1/players/{player}/actions' }) : e.message; });
        } else done();
      },
      revealLinked: function () {
        S.dialog = { kind: 'reveal', reason: '', error: '' };
      },
      confirmReveal: function () {
        var d = S.dialog;
        if (String(d.reason || '').trim().length < 8) { d.error = t('action.reasonShort'); return; }
        S.prof.reveal = true;
        audit('player.links.reveal', 'player:' + S.prof.data.id, d.reason);
        S.dialog = null;
        toast(t('linked.revealed'), 'ok');
      },

      // Review ----------------------------------------------------------------------------------
      pickCase: function (id) { if (demo) loadCase(id); else liveCase(id); },
      reviewCases: function () {
        var f = S.review.filter;
        return S.review.cases.filter(function (c) { return f === 'all' || (f === 'open' ? c.status === 'open' && !c.voted : f === 'voted' ? c.voted && c.status === 'open' : c.status === 'closed'); });
      },
      currentCase: function () { return S.review.cases.find(function (c) { return c.id === S.review.sel; }) || null; },
      choose: function (c) { S.review.choice = c; },
      submitVote: function () {
        var c = S.currentCase();
        if (!c || !S.review.choice) return;
        var choice = S.review.choice;
        var done = function () {
          c.voted = true;
          if (c.votes) c.votes[choice === 'cheating' ? 'cheating' : choice === 'clean' ? 'clean' : 'unsure'] += 1;
          S.review.session.voted += 1;
          if (choice === (c.probability > 0.7 ? 'cheating' : 'clean')) S.review.session.agreed += 1;
          audit('review.vote', 'case:' + c.id, choice + (S.review.note ? ': ' + S.review.note : ''));
          toast(t('review.voted', { id: c.id }), 'ok');
          var next = S.reviewCases().find(function (x) { return x.id !== c.id; });
          if (next) S.pickCase(next.id);
        };
        if (api) api.vote(c.id, choice, S.review.juror).then(done).catch(function (e) { toast(e.message, 'bad'); });
        else done();
      },
      closeCase: function () {
        var c = S.currentCase();
        if (!c) return;
        var done = function (outcome) {
          c.status = 'closed';
          c.outcome = outcome || { decision: c.votes && c.votes.cheating > c.votes.clean ? 'Guilty' : 'Inconclusive', cheating_weight: c.votes ? c.votes.cheating * 0.86 : 0, clean_weight: c.votes ? c.votes.clean * 0.84 : 0, unsure: c.votes ? c.votes.unsure : 0, votes: c.votes ? c.votes.cheating + c.votes.clean + c.votes.unsure : 0, closed_ms: Date.now() };
          audit('review.close', 'case:' + c.id, 'decision ' + c.outcome.decision);
          toast(t('review.closed', { id: c.id }), 'ok');
        };
        if (api) api.closeCase(c.id).then(done).catch(function (e) { toast(e.message, 'bad'); });
        else done();
      },

      // Rules -------------------------------------------------------------------------------------
      setRulesMode: function (m) { S.rules.mode = m; S.setRulesScope(); },
      setRulesScope: function () { if (demo) demoRules(); else liveRest(); },
      rulesList: function () {
        var cat = S.rules.cat;
        return VK.RULES.filter(function (r) { return cat === 'all' || r.cat === cat; });
      },
      ruleConf: function (id) { return S.rules.conf[id] || { on: false, thr: VK.RULE[id].def }; },
      ruleMeta: function (id) { return VK.RULE[id]; },
      fp: function (id) { var c = S.ruleConf(id); return VK.fpRate(VK.RULE[id], c.thr); },
      fpText: function (id) { return VK.smallPct(S.fp(id)); },
      fpOneIn: function (id) { return VK.oneIn(S.fp(id)); },
      fpClass: function (id) { var f = S.fp(id); return f > 0.002 ? 'vk-red' : f > 0.0005 ? 'vk-gold' : 'vk-green'; },
      ruleVal: function (id, v) { var r = VK.RULE[id]; return VK.num(v, r.step < 1 ? (r.step < 0.01 ? 3 : 2) : 0) + ' ' + r.unit; },
      policyFp: function (level) { return VK.policyFp(S.rules.policy[level], S.rules.policy.min_rules_for_enforcement); },
      aimRecall: function () {
        var d = S.rules.aim;
        if (!d) return 0;
        var thr = S.ruleConf('aim.model').thr;
        var n = d.cheat.length;
        var tot = d.cheat.reduce(function (s, v) { return s + v; }, 0);
        var above = d.cheat.reduce(function (s, v, i) { return s + ((i + 0.5) / n >= thr ? v : 0); }, 0);
        return above / tot;
      },
      rulesDirty: function () { return S.rules.saved !== JSON.stringify({ c: S.rules.conf, p: S.rules.policy }); },
      saveRules: function () {
        var key = S.rules.game + ':' + S.rules.mode;
        var done = function () {
          if (demo) { demo.rulesByMode[key] = JSON.parse(JSON.stringify(S.rules.conf)); demo.policyByMode[key] = JSON.parse(JSON.stringify(S.rules.policy)); }
          S.rules.saved = JSON.stringify({ c: S.rules.conf, p: S.rules.policy });
          audit('rule.update', 'mode:' + key, t('rules.savedDetail'));
          toast(t('rules.saved', { scope: S.gameName(S.rules.game) + ' / ' + t('mode.' + S.rules.mode) }), 'ok');
        };
        if (api) api.need('PUT', '/v1/config/rules', { game: S.rules.game, mode: S.rules.mode, rules: S.rules.conf, policy: S.rules.policy }).then(done).catch(function (e) { toast(missing(e) ? t('common.needsEndpoint', { path: 'PUT /v1/config/rules' }) : e.message, 'bad'); });
        else done();
      },
      resetRules: function () { if (demo) demoRules(); },
      resetRule: function (id) { S.rules.conf[id].thr = VK.RULE[id].def; },
      modesOf: function (gid) { var g = VK.GAMES.find(function (x) { return x.id === gid; }); return g ? g.modes : []; },

      // Tiers ---------------------------------------------------------------------------------------
      tierConf: function () { return S.tiersConf.find(function (x) { return x.id === S.tiersGame; }) || {}; },
      toggleTier: function (k) {
        var c = S.tierConf();
        if (k === 'server') return;
        if (k === 'kernel') { S.dialog = { kind: 'kernel' }; return; }
        c[k] = !c[k];
        audit('tier.update', 'game:' + S.tiersGame, k + (c[k] ? ' on' : ' off'));
        toast(t(c[k] ? 'tiers.enabled' : 'tiers.disabled', { tier: t('tiers.' + k + '.name'), game: S.gameName(S.tiersGame) }), 'ok');
      },

      // Integrations ----------------------------------------------------------------------------------
      serversList: function () {
        var q = String(S.integ.q || '').toLowerCase();
        return S.integ.servers.filter(function (s) { return (S.integ.game === 'all' || s.game === S.integ.game) && (!q || s.id.indexOf(q) >= 0 || s.region.indexOf(q) >= 0); });
      },
      pluginName: function (id) { var p = VK.PLUGINS.find(function (x) { return x.id === id; }); return p ? p.name : id; },
      plugins: function () { return VK.PLUGINS; },
      openWizard: function (game) {
        var w = S.integ.wizard;
        w.open = true; w.step = 0; w.game = game || 'ironfall'; w.key = ''; w.test = ''; w.keyName = w.game + '-ingest-2';
        w.plugin = w.game === 'skyreach' ? 'csharp' : w.game === 'riftbound' ? 'godot' : 'c-abi';
        setTimeout(function () { var el = document.getElementById('wizard'); if (el) el.scrollIntoView({ behavior: VK.reducedMotion() ? 'auto' : 'smooth', block: 'start' }); }, 50);
      },
      wizardNext: function () {
        var w = S.integ.wizard;
        if (w.step === 1 && !w.key) {
          w.key = 'vk_live_' + Array.from({ length: 32 }, function () { return '0123456789abcdef'[Math.floor(Math.random() * 16)]; }).join('');
          audit('key.create', 'key:' + w.keyName, 'roles ingest');
        }
        w.step = Math.min(4, w.step + 1);
      },
      wizardBack: function () { var w = S.integ.wizard; w.step = Math.max(0, w.step - 1); },
      wizardTest: function () {
        var w = S.integ.wizard;
        w.test = 'wait';
        setTimeout(function () { w.test = 'ok'; }, 1400);
      },
      wizardFinish: function () {
        var w = S.integ.wizard;
        S.integ.servers = [{ id: w.game.slice(0, 3) + '-' + w.region + '-' + String(S.integ.servers.length + 1).padStart(2, '0'), game: w.game, region: w.region, plugin: w.plugin, version: '0.1.1', events_s: 120, p95_ms: 3, players: 2, last_seen_ms: Date.now(), status: 'healthy', key: w.keyName }].concat(S.integ.servers);
        w.open = false;
        toast(t('integ.connected'), 'ok');
      },
      snippet: function () {
        var w = S.integ.wizard;
        var base = window.location.origin.indexOf('http') === 0 ? window.location.origin : 'http://127.0.0.1:7420';
        return VK.snippets(w.plugin, base, w.key || 'vk_live_...');
      },

      // Webhooks ----------------------------------------------------------------------------------------
      hook: function () { return S.hooks.list.find(function (h) { return h.id === S.hooks.sel; }) || S.hooks.list[0]; },
      hookDeliveries: function () {
        var f = S.hooks.filter;
        return S.hooks.deliveries.filter(function (d) { return d.hook === S.hooks.sel && (f === 'all' || (f === 'ok' ? d.code < 300 : d.code >= 300)); }).slice(0, 14);
      },
      testHook: function (id) {
        S.hooks.testing = id;
        var h = S.hooks.list.find(function (x) { return x.id === id; });
        var done = function (code, ms) {
          S.hooks.testing = '';
          var d = { id: 'dlv_' + Math.random().toString(16).slice(2).padEnd(32, '0').slice(0, 32), hook: id, event: 'test', code: code, attempts: 1, latency_ms: ms, at_ms: Date.now() };
          S.hooks.deliveries = [d].concat(S.hooks.deliveries);
          audit('webhook.test', 'webhook:' + h.name, 'HTTP ' + code + ' in ' + ms + ' ms');
          toast(t(code < 300 ? 'hooks.testOk' : 'hooks.testBad', { name: h.name, code: code, ms: ms }), code < 300 ? 'ok' : 'bad');
        };
        if (api) api.need('POST', '/v1/webhooks/' + id + '/test').then(function (r) { done(r.status, r.latency_ms); }).catch(function (e) { S.hooks.testing = ''; toast(missing(e) ? t('common.needsEndpoint', { path: 'POST /v1/webhooks/{id}/test' }) : e.message, 'bad'); });
        else setTimeout(function () { done(h.kind === 'http' && Math.random() < 0.2 ? 503 : 200, 40 + Math.round(Math.random() * 120)); }, 900);
      },
      toggleHook: function (h) { h.on = !h.on; audit('webhook.update', 'webhook:' + h.name, h.on ? 'enabled' : 'disabled'); },
      toggleHookEvent: function (h, ev) {
        h.events = h.events.indexOf(ev) >= 0 ? h.events.filter(function (x) { return x !== ev; }) : h.events.concat([ev]);
      },
      newHook: function () {
        S.dialog = { kind: 'hook', name: '', url: 'http://', format: 'http', events: ['verdict', 'action'], min_action: 'review', secret: Math.random().toString(16).slice(2) + Math.random().toString(16).slice(2), error: '' };
      },
      saveHook: function () {
        var d = S.dialog;
        if (!/^[a-z0-9-]{3,}$/.test(d.name)) { d.error = t('hooks.badName'); return; }
        if (!/^https?:\/\/\S+$/.test(d.url)) { d.error = t('hooks.badUrl'); return; }
        var h = { id: 'wh' + (S.hooks.list.length + 1) + Date.now() % 1000, name: d.name, kind: d.format, url: d.url, events: d.events.slice(), min_action: d.min_action, on: true, ok: 1, last_ms: null, secret: true };
        S.hooks.list = S.hooks.list.concat([h]);
        S.hooks.sel = h.id;
        audit('webhook.create', 'webhook:' + h.name, h.events.join(', '));
        S.dialog = null;
        toast(t('hooks.created', { name: h.name }), 'ok');
      },
      toggleDialogEvent: function (ev) { var d = S.dialog; d.events = d.events.indexOf(ev) >= 0 ? d.events.filter(function (x) { return x !== ev; }) : d.events.concat([ev]); },
      signatureExample: function () {
        return 'Valkyr-Signature: t=' + S.now + ',v1=' + VK.fakeHmac(String(S.now)) + '\nValkyr-Event: action\nValkyr-Delivery: dlv_' + VK.fakeHmac('d').slice(0, 32);
      },

      // Bans --------------------------------------------------------------------------------------------
      bansList: function () {
        var b = S.bans;
        var q = String(b.q || '').trim().toLowerCase();
        return b.list.filter(function (x) {
          return (b.status === 'all' || x.status === b.status) && (b.action === 'all' || x.action === b.action) && (b.game === 'all' || x.game === b.game) &&
            (!q || x.name.toLowerCase().indexOf(q) >= 0 || String(x.player).indexOf(q) === 0 || x.reason.toLowerCase().indexOf(q) >= 0);
        });
      },
      bansPage: function () { var l = S.bansList(); return l.slice(S.bans.page * 12, S.bans.page * 12 + 12); },
      bansPages: function () { return Math.max(1, Math.ceil(S.bansList().length / 12)); },
      isSel: function (id) { return S.bans.sel.indexOf(id) >= 0; },
      toggleSel: function (id) { S.bans.sel = S.isSel(id) ? S.bans.sel.filter(function (x) { return x !== id; }) : S.bans.sel.concat([id]); },
      pageSelState: function () {
        var ids = S.bansPage().map(function (x) { return x.id; });
        var n = ids.filter(function (id) { return S.isSel(id); }).length;
        return n === 0 ? 'false' : n === ids.length ? 'true' : 'mixed';
      },
      togglePageSel: function () {
        var ids = S.bansPage().map(function (x) { return x.id; });
        if (S.pageSelState() === 'true') S.bans.sel = S.bans.sel.filter(function (x) { return ids.indexOf(x) < 0; });
        else S.bans.sel = S.bans.sel.concat(ids.filter(function (x) { return !S.isSel(x); }));
      },
      bulk: function (kind) {
        S.dialog = { kind: 'bulk', op: kind, count: S.bans.sel.length, typed: '', reason: '', error: '', word: kind === 'revoke' ? 'REVOKE' : kind === 'extend' ? 'EXTEND' : 'EXPORT' };
      },
      confirmBulk: function () {
        var d = S.dialog;
        if (d.op !== 'export' && String(d.reason || '').trim().length < 8) { d.error = t('action.reasonShort'); return; }
        if (d.count >= 5 && d.op === 'revoke' && String(d.typed).trim().toUpperCase() !== d.word) { d.error = t('bans.typeToConfirm', { word: d.word }); return; }
        var ids = S.bans.sel.slice();
        if (d.op === 'export') {
          var rows = S.bans.list.filter(function (b) { return ids.indexOf(b.id) >= 0; });
          VK.download('valkyr-bans.csv', VK.toCsv(rows, ['id', 'player', 'name', 'game', 'action', 'status', 'reason', 'by', 'at_ms', 'expires_ms']), 'text/csv');
        } else {
          S.bans.list = S.bans.list.map(function (b) {
            if (ids.indexOf(b.id) < 0) return b;
            if (d.op === 'revoke') return Object.assign({}, b, { status: 'revoked' });
            return Object.assign({}, b, { expires_ms: b.expires_ms ? b.expires_ms + 7 * 86400000 : null });
          });
        }
        audit('ban.bulk.' + d.op, ids.length + ' bans', d.reason || '');
        toast(t('bans.bulkDone', { n: ids.length, op: t('bans.op.' + d.op) }), 'ok');
        S.bans.sel = [];
        S.dialog = null;
      },
      appeal: function () { return S.bans.appeals.find(function (a) { return a.id === S.bans.appealSel; }) || S.bans.appeals[0]; },
      decideAppeal: function (decision) {
        var a = S.appeal();
        S.dialog = { kind: 'appeal', decision: decision, id: a.id, name: a.name, reason: '', error: '', clear: decision === 'accept' };
      },
      confirmAppeal: function () {
        var d = S.dialog;
        if (String(d.reason || '').trim().length < 8) { d.error = t('action.reasonShort'); return; }
        var a = S.bans.appeals.find(function (x) { return x.id === d.id; });
        a.status = d.decision === 'accept' ? 'accepted' : 'denied';
        S.bans.list = S.bans.list.map(function (b) { return b.id === a.ban ? Object.assign({}, b, { status: d.decision === 'accept' ? 'revoked' : 'active' }) : b; });
        audit('appeal.' + d.decision, 'appeal:' + a.id, d.reason);
        var after = function () { toast(t('bans.appealDone', { name: a.name }), 'ok'); S.dialog = null; };
        if (api && d.clear) api.clear(a.player).then(after).catch(function (e) { d.error = e.message; });
        else after();
      },
      pendingAppeals: function () { return S.bans.appeals.filter(function (a) { return a.status === 'pending'; }).length; },

      // Team ---------------------------------------------------------------------------------------------
      membersList: function () {
        var q = String(S.team.q || '').toLowerCase();
        return S.team.members.filter(function (m) { return !q || m.name.toLowerCase().indexOf(q) >= 0 || m.email.indexOf(q) >= 0 || m.role.indexOf(q) >= 0; });
      },
      auditList: function () {
        var q = String(S.team.auditQ || '').toLowerCase();
        return S.team.audit.filter(function (e) { return !q || (e.actor + ' ' + e.action + ' ' + e.target + ' ' + e.detail).toLowerCase().indexOf(q) >= 0; }).slice(0, 60);
      },
      roleOptions: function () { return ['owner', 'admin', 'moderator', 'reviewer', 'viewer'].map(function (r) { return { value: r, label: t('role.' + r) }; }); },
      perms: function () { return ['view', 'review', 'act', 'ban', 'configure', 'keys', 'team', 'export', 'privacy']; },
      roleHas: function (role, perm) { return (ROLE_PERMS[role] || []).indexOf(perm) >= 0; },
      changeRole: function (m) { audit('member.role', 'user:' + m.email, 'role ' + m.role); toast(t('team.roleChanged', { name: m.name, role: t('role.' + m.role) }), 'ok'); },
      previewRole: function () { S.user.role = S.team.preview; toast(t('team.previewing', { role: t('role.' + S.team.preview) })); },
      invite: function () { S.dialog = { kind: 'invite', email: '', role: 'reviewer', error: '' }; },
      confirmInvite: function () {
        var d = S.dialog;
        if (!/^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(d.email)) { d.error = t('team.badEmail'); return; }
        S.team.members = S.team.members.concat([{ id: 'u' + Date.now(), name: d.email.split('@')[0], email: d.email, role: d.role, last_active_ms: null, mfa: false, sso: false, invited: true }]);
        audit('member.invite', 'user:' + d.email, 'role ' + d.role);
        toast(t('team.invited', { email: d.email }), 'ok');
        S.dialog = null;
      },
      newKey: function () { S.dialog = { kind: 'key', name: '', roles: ['read'], juror: '', secret: '', error: '' }; },
      toggleKeyRole: function (r) { var d = S.dialog; d.roles = d.roles.indexOf(r) >= 0 ? d.roles.filter(function (x) { return x !== r; }) : d.roles.concat([r]); },
      createKey: function () {
        var d = S.dialog;
        if (!/^[a-z0-9-]{3,40}$/.test(d.name)) { d.error = t('keys.badName'); return; }
        if (!d.roles.length) { d.error = t('keys.noRoles'); return; }
        d.secret = 'vk_live_' + Array.from({ length: 40 }, function () { return '0123456789abcdefghijklmnopqrstuvwxyz'[Math.floor(Math.random() * 36)]; }).join('');
        var k = { id: 'k' + Date.now(), name: d.name, roles: d.roles.slice(), prefix: d.secret.slice(0, 12), created_ms: Date.now(), last_used_ms: null, by: S.user.name, juror: d.juror ? Number(d.juror) : null };
        S.team.keys = [k].concat(S.team.keys);
        S.integ.keys = S.team.keys;
        audit('key.create', 'key:' + k.name, 'roles ' + k.roles.join(', '));
      },
      revokeKey: function (k) { S.dialog = { kind: 'revoke', key: k.id, name: k.name, typed: '', error: '' }; },
      confirmRevoke: function () {
        var d = S.dialog;
        if (d.typed !== d.name) { d.error = t('keys.typeName'); return; }
        S.team.keys = S.team.keys.filter(function (k) { return k.id !== d.key; });
        S.integ.keys = S.team.keys;
        audit('key.revoke', 'key:' + d.name, 'revoked');
        toast(t('keys.revoked', { name: d.name }), 'ok');
        S.dialog = null;
      },
      copy: function (text) {
        var ok = function () { toast(t('common.copied'), 'ok'); };
        if (navigator.clipboard) navigator.clipboard.writeText(text).then(ok, function () { toast(t('common.copyFailed'), 'bad'); });
      },
      exportAudit: function () { VK.download('valkyr-audit.csv', VK.toCsv(S.team.audit, ['at_ms', 'actor', 'action', 'target', 'detail']), 'text/csv'); audit('export.create', 'export:audit.csv', S.team.audit.length + ' rows'); },

      // Settings ----------------------------------------------------------------------------------------------
      saveSettings: function () {
        var done = function () { audit('settings.update', 'settings:retention', 'telemetry ' + S.settings.retention.telemetry + ' days'); S.settingsSaved = JSON.stringify(S.settings); toast(t('settings.saved'), 'ok'); };
        if (api) api.need('PUT', '/v1/settings', S.settings).then(done).catch(function (e) { toast(missing(e) ? t('common.needsEndpoint', { path: 'PUT /v1/settings' }) : e.message, 'bad'); });
        else done();
      },
      settingsDirty: function () { return S.settingsSaved !== JSON.stringify(S.settings); },
      exportData: function (what) {
        var fmt = S.settings.export.format;
        var rows = what === 'bans' ? S.bans.list : what === 'audit' ? S.team.audit : S.ov.signals;
        if (fmt === 'csv') VK.download('valkyr-' + what + '.csv', VK.toCsv(rows, Object.keys(rows[0] || {})), 'text/csv');
        else VK.download('valkyr-' + what + '.json', JSON.stringify(rows, null, 2), 'application/json');
        audit('export.create', 'export:' + what + '.' + fmt, rows.length + ' rows');
      },
      playerExport: function () { S.dialog = { kind: 'dsr', id: '', type: 'export', error: '' }; },
      confirmDsr: function () {
        var d = S.dialog;
        if (!/^\d{3,20}$/.test(String(d.id).trim())) { d.error = t('settings.badId'); return; }
        audit('privacy.' + d.type, 'player:' + d.id, d.type === 'erase' ? 'erasure scheduled' : 'export prepared');
        toast(t(d.type === 'erase' ? 'settings.eraseQueued' : 'settings.exportQueued', { id: d.id }), 'ok');
        S.dialog = null;
      }
    };
  }

  // Integration snippets shown by the setup wizard.
  VK.snippets = function (plugin, base, key) {
    var s = {
      'c-abi': '<span class="c">// game server, C ABI (bindings/c/valkyr.h)</span>\n<span class="k">ValkyrClient</span>* vk = valkyr_connect(<span class="s">"' + base + '"</span>, <span class="s">"' + key + '"</span>);\nvalkyr_frame(vk, match_id, player_id, &frame);   <span class="c">// every tick</span>\nvalkyr_shot(vk, match_id, player_id, &shot);\nvalkyr_flush(vk);                                <span class="c">// batches to POST /v1/matches/{id}/events</span>',
      csharp: '<span class="c">// Unity or .NET (bindings/csharp/Valkyr.cs)</span>\n<span class="k">var</span> vk = <span class="k">new</span> ValkyrClient(<span class="s">"' + base + '"</span>, <span class="s">"' + key + '"</span>);\nvk.Frame(matchId, player, position, yaw, pitch, onGround);\nvk.Shot(matchId, player, origin, direction, hit);\n<span class="k">await</span> vk.FlushAsync();',
      godot: '<span class="c"># Godot 4 (bindings/godot/valkyr.gd)</span>\n<span class="k">var</span> vk = Valkyr.new(<span class="s">"' + base + '"</span>, <span class="s">"' + key + '"</span>)\nvk.frame(match_id, player_id, global_position, rotation_degrees.y, aim_pitch)\nvk.flush()',
      http: '<span class="c"># any language: POST a telemetry batch</span>\ncurl -X POST ' + base + '/v1/matches/m-1/events \\\n  -H <span class="s">"Authorization: Bearer ' + key + '"</span> \\\n  -H <span class="s">"Content-Type: application/json"</span> \\\n  -d <span class="s">\'{"events":[{"type":"frame","player":7,"seq":1,"client_time_ms":0,"server_time_ms":30,"position":{"x":0,"y":0,"z":0},"yaw":0,"pitch":0,"on_ground":true,"jump":false}]}\'</span>'
    };
    return s[plugin] || s.http;
  };

  VK.fakeHmac = function (seed) {
    var h = 2166136261;
    var out = '';
    for (var i = 0; i < 64; i++) {
      h ^= (seed.charCodeAt(i % seed.length) || 7) + i;
      h = Math.imul(h, 16777619) >>> 0;
      out += (h & 15).toString(16);
    }
    return out;
  };

  VK.toCsv = function (rows, cols) {
    var q = function (v) { v = v === null || v === undefined ? '' : Array.isArray(v) ? v.join(' ') : String(v); return /[",\n]/.test(v) ? '"' + v.replace(/"/g, '""') + '"' : v; };
    return [cols.join(',')].concat(rows.map(function (r) { return cols.map(function (c) { return q(r[c]); }).join(','); })).join('\n') + '\n';
  };

  VK.download = function (name, text, type) {
    var blob = new Blob([text], { type: type });
    var a = document.createElement('a');
    a.href = URL.createObjectURL(blob);
    a.download = name;
    document.body.appendChild(a);
    a.click();
    setTimeout(function () { URL.revokeObjectURL(a.href); a.remove(); }, 1000);
  };

  // Boot -----------------------------------------------------------------------------------------
  VK.start = function () {
    var V = window.V;
    var q = query();
    if (q.still) document.documentElement.classList.add('vk-still');
    V.config.globals.t = VK.t;
    V.config.globals.VK = VK;
    VK.registerCharts(V);
    VK.registerControls(V);
    VK.registerScenes(V);
    S = V.store('app', definition(q));
    VK.app = S;

    var html = document.documentElement;
    V.effect(function () {
      window.VK_applyScheme(S.theme);
      VK.store.set('vk.theme', S.theme);
    });
    V.effect(function () {
      html.setAttribute('lang', S.lang === 'pt' ? 'pt-BR' : S.lang);
      VK.store.set('vk.lang', S.lang);
      document.title = (S.stage === 'app' ? t('nav.' + S.route) + ' | ' : '') + 'Valkyr';
    });

    window.addEventListener('hashchange', function () {
      var hh = window.location.hash;
      if ((hh === '#demo' || hh === '#/demo') && S.stage !== 'app') { history.replaceState(null, '', window.location.pathname + window.location.search + '#/overview'); S.startDemo(); return; }
      onHash();
    });
    document.addEventListener('keydown', function (e) {
      if (e.key === 'Escape') {
        if (S.dialog) { S.dialog = null; e.preventDefault(); }
        else if (S.navOpen) S.navOpen = false;
        else if (S.results.length) { S.results = []; S.search = ''; }
      }
      if (e.key === '/' && S.stage === 'app' && !/INPUT|TEXTAREA/.test((document.activeElement || {}).tagName || '')) {
        var s = document.getElementById('vk-search');
        if (s && s.offsetParent) { e.preventDefault(); s.focus(); }
      }
    });

    // #demo (or ?demo) opens the dashboard on generated data with no server.
    var h = window.location.hash;
    if (q.demo || h === '#demo' || h === '#/demo') {
      if (h === '#demo' || h === '#/demo') history.replaceState(null, '', window.location.pathname + window.location.search + '#/overview');
      S.startDemo();
    } else if (q.login === '2fa') { S.stage = '2fa'; S.login.preview = true; }
    else if (S.conn.key) S.connect();
    if (S.stage === 'login') S.probeServer();
    S.ready = true;
  };
})();
