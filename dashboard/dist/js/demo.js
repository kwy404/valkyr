/* Demo mode: a deterministic, self contained simulation of a studio running
   valkyr on three games. It produces the same shapes the server API returns
   (Verdict, TrustReport, Flag, ActionItem, CaseSummary, AuditEntry ...) plus
   the extra resources listed in API-NEEDS.md, so every screen can be shown
   and screenshotted without a server. Nothing here talks to the network. */
(function () {
  'use strict';
  var VK = window.VK;

  var GAMES = [
    { id: 'ironfall', name: 'Ironfall', genre: 'tactical', color: 'gold', icon: 'target', modes: ['competitive', 'casual', 'deathmatch'], maps: ['basalt', 'harbor', 'saltworks'], share: 0.52, tiers: { server: true, client: true, kernel: false } },
    { id: 'skyreach', name: 'Skyreach Arena', genre: 'arena', color: 'cyan', icon: 'zap', modes: ['ranked', 'quickplay', 'duel'], maps: ['aerie', 'basalt'], share: 0.31, tiers: { server: true, client: false, kernel: false } },
    { id: 'riftbound', name: 'Riftbound', genre: 'survival', color: 'violet', icon: 'shield-crest', modes: ['solo', 'squads'], maps: ['dunmoor', 'saltworks'], share: 0.17, tiers: { server: true, client: true, kernel: false } }
  ];

  // Map layouts on a 100 x 78 grid: walls, navigation points and sites.
  var MAPS = {
    basalt: {
      name: 'Basalt',
      walls: [[0, 0, 100, 2], [0, 76, 100, 2], [0, 0, 2, 78], [98, 0, 2, 78], [18, 14, 6, 22], [30, 30, 22, 5], [62, 10, 5, 26], [74, 40, 16, 6], [12, 50, 22, 6], [44, 48, 6, 20], [58, 58, 24, 5], [36, 10, 14, 5]],
      nav: [[8, 8], [28, 8], [55, 6], [88, 8], [10, 30], [40, 22], [56, 22], [82, 26], [8, 66], [26, 40], [52, 40], [70, 32], [90, 56], [30, 66], [60, 70], [88, 70], [38, 58]],
      sites: [{ k: 'A', x: 78, y: 12, r: 9 }, { k: 'B', x: 20, y: 64, r: 9 }]
    },
    harbor: {
      name: 'Harbor Nine',
      walls: [[0, 0, 100, 2], [0, 76, 100, 2], [0, 0, 2, 78], [98, 0, 2, 78], [14, 12, 30, 5], [56, 12, 30, 5], [14, 60, 30, 5], [56, 60, 30, 5], [46, 26, 8, 26], [24, 30, 6, 18], [70, 30, 6, 18]],
      nav: [[8, 8], [50, 8], [92, 8], [8, 38], [36, 24], [64, 24], [92, 38], [36, 52], [64, 52], [8, 70], [50, 70], [92, 70], [16, 38], [84, 38]],
      sites: [{ k: 'A', x: 86, y: 38, r: 8 }, { k: 'B', x: 14, y: 38, r: 8 }]
    },
    saltworks: {
      name: 'Saltworks',
      walls: [[0, 0, 100, 2], [0, 76, 100, 2], [0, 0, 2, 78], [98, 0, 2, 78], [20, 20, 12, 12], [44, 8, 4, 30], [60, 22, 18, 6], [20, 48, 30, 5], [66, 44, 6, 22], [82, 10, 6, 16], [32, 62, 16, 5]],
      nav: [[8, 8], [36, 12], [56, 10], [90, 6], [12, 38], [36, 36], [56, 36], [84, 34], [8, 66], [28, 58], [56, 56], [80, 70], [92, 50], [52, 70]],
      sites: [{ k: 'A', x: 88, y: 62, r: 8 }, { k: 'B', x: 12, y: 12, r: 8 }]
    },
    aerie: {
      name: 'Aerie',
      walls: [[0, 0, 100, 2], [0, 76, 100, 2], [0, 0, 2, 78], [98, 0, 2, 78], [40, 30, 20, 18], [14, 14, 10, 10], [76, 14, 10, 10], [14, 54, 10, 10], [76, 54, 10, 10], [46, 6, 8, 10], [46, 62, 8, 10]],
      nav: [[8, 39], [92, 39], [30, 10], [70, 10], [30, 68], [70, 68], [30, 39], [70, 39], [50, 22], [50, 56], [8, 8], [92, 70]],
      sites: [{ k: 'C', x: 50, y: 39, r: 6 }]
    },
    dunmoor: {
      name: 'Dunmoor',
      walls: [[0, 0, 100, 2], [0, 76, 100, 2], [0, 0, 2, 78], [98, 0, 2, 78], [10, 10, 14, 8], [34, 26, 10, 10], [58, 8, 12, 12], [78, 30, 10, 18], [20, 46, 16, 8], [50, 50, 12, 14], [80, 62, 12, 8]],
      nav: [[6, 30], [28, 20], [50, 18], [76, 22], [94, 50], [70, 44], [46, 40], [24, 62], [44, 70], [70, 72], [8, 70], [90, 8]],
      sites: [{ k: 'Z', x: 46, y: 40, r: 14 }]
    }
  };

  var SYL = ['nyx', 'vex', 'kai', 'ro', 'zen', 'mor', 'tal', 'ash', 'fen', 'lux', 'dra', 'sol', 'vy', 'ka', 'iro', 'ren', 'obi', 'jun', 'eko', 'sar', 'quin', 'bly', 'tor', 'hal', 'ryn', 'cze', 'mav', 'pix', 'gral', 'oro'];
  var WORDS = ['Runner', 'Wolf', 'Static', 'Ember', 'Flick', 'Ghost', 'Drift', 'Volt', 'Hex', 'Shade', 'Pulse', 'Raven', 'Spark', 'Frost', 'Nova', 'Blitz', 'Echo', 'Fang', 'Orbit', 'Saber'];
  var REGIONS = ['eu-west', 'eu-north', 'na-east', 'na-west', 'sa-east', 'ap-tokyo', 'ap-sydney'];
  var PLATFORMS = ['pc', 'pc', 'pc', 'console', 'cloud'];

  function nameFor(r) {
    var a = r.pick(SYL);
    var b = r.pick(SYL);
    switch (r.int(0, 5)) {
      case 0: return a.charAt(0).toUpperCase() + a.slice(1) + r.pick(WORDS);
      case 1: return a + b + '_' + r.int(1, 99);
      case 2: return r.pick(WORDS) + b.charAt(0).toUpperCase() + b.slice(1);
      case 3: return (a + b).toUpperCase();
      case 4: return a.charAt(0).toUpperCase() + a.slice(1) + b + r.int(10, 999);
      default: return r.pick(WORDS).toLowerCase() + '.' + a;
    }
  }

  function hex(r, n) {
    var s = '';
    for (var i = 0; i < n; i++) s += '0123456789abcdef'[r.int(0, 15)];
    return s;
  }

  // Engine style flag summaries, as valkyr-core writes them.
  function summary(rule, v, thr) {
    var f = function (x, d) { return Number(x).toFixed(d === undefined ? 1 : d); };
    switch (rule.id) {
      case 'movement.speed': return 'moved at ' + f(v) + ' m/s, limit ' + f(thr) + ' m/s';
      case 'movement.fly': return 'airborne for ' + f(v) + ' s without ground contact, limit ' + f(thr) + ' s';
      case 'movement.teleport': return 'position jumped ' + f(v) + ' m in one frame, limit ' + f(thr) + ' m';
      case 'movement.noclip': return 'body overlapped world geometry by ' + f(v, 0) + ' cm';
      case 'movement.bhop': return f(v, 0) + ' consecutive frame perfect jumps';
      case 'view.pitch': return 'pitch ' + f(90 + v) + ' deg is outside the -90..90 range';
      case 'view.spin': return 'view turned at ' + f(v, 0) + ' deg/s for 600 ms';
      case 'aim.snap': return f(v, 0) + ' one frame snaps onto targets followed by shots within 10 s';
      case 'aim.trigger': return 'median crosshair on target to shot delay ' + f(v, 0) + ' ms over 24 samples';
      case 'aim.reaction': return 'median time from first sight to hit ' + f(v, 0) + ' ms over 18 samples';
      case 'aim.model': return 'aim model aim v3 scores ' + f(v, 3) + '; top factors: snap_rate, trigger_delay_ms, overshoot_ratio';
      case 'combat.fire_rate': return 'fired ' + f(v, 0) + '% faster than the weapon allows';
      case 'combat.range': return 'hit landed ' + f(v, 0) + ' m beyond weapon range';
      case 'combat.through_wall': return f(v, 0) + ' hits through solid geometry';
      case 'combat.silent_aim': return 'hit registered ' + f(v, 0) + ' deg away from the view direction';
      case 'info.wallhack': return 'tracked hidden enemies ' + f(v * 100, 0) + '% of the time they were occluded';
      case 'info.decoy': return 'reacted to ' + f(v, 0) + ' server only decoys that no honest client can see';
      case 'network.timescale': return 'client clock ran ' + f(v) + '% fast over 30 s';
      case 'network.fake_lag': return 'packet bursts score ' + f(v, 2) + ' (choke then flush)';
      case 'network.macro': return 'input timing regularity ' + f(v, 3) + ' over 400 inputs';
      case 'economy.dupe': return f(v, 0) + ' item ids seen twice in one inventory';
      case 'economy.gain': return 'currency gained ' + f(v) + 'x faster than the mode allows';
      case 'account.smurf': return 'skill z score ' + f(v) + ' for an account of 6 matches';
      case 'account.alt': return 'linked to a restricted account, score ' + f(v, 2);
      default: return 'client reported ' + f(v, 0) + ' integrity problems';
    }
  }

  function evidenceName(rule) {
    return {
      'movement.speed': 'horizontal_speed', 'movement.fly': 'airborne_time', 'movement.teleport': 'frame_displacement', 'movement.noclip': 'overlap',
      'movement.bhop': 'perfect_hops', 'view.pitch': 'pitch_excess', 'view.spin': 'angular_speed', 'aim.snap': 'snaps', 'aim.trigger': 'median_delay',
      'aim.reaction': 'median_reaction', 'aim.model': 'probability', 'combat.fire_rate': 'rate_excess', 'combat.range': 'range_excess',
      'combat.through_wall': 'occluded_hits', 'combat.silent_aim': 'view_hit_angle', 'info.wallhack': 'occluded_tracking', 'info.decoy': 'decoy_reactions',
      'network.timescale': 'clock_drift', 'network.fake_lag': 'burst_score', 'network.macro': 'regularity', 'economy.dupe': 'duplicates',
      'economy.gain': 'gain_ratio', 'account.smurf': 'skill_z', 'account.alt': 'link_score', 'client.signal': 'problems'
    }[rule.id] || 'value';
  }

  // A value that fires the rule, at a given strength (0 = just over, 1 = blatant).
  function firingValue(rule, strength, r) {
    var span = rule.dir === 'below' ? rule.def - rule.min : rule.max - rule.def;
    var v = rule.dir === 'below' ? rule.def - span * (0.1 + 0.8 * strength) * r.range(0.8, 1.1) : rule.def + span * (0.08 + 0.7 * strength) * r.range(0.8, 1.1);
    if (rule.step >= 1) v = Math.round(v);
    return v;
  }

  function Demo(seed) {
    var r = VK.rng(seed || 7420);
    var now = Date.now();
    var self = this;
    this.r = r;
    this.now = now;
    this.games = GAMES;
    this.maps = MAPS;

    // Players ---------------------------------------------------------------
    var players = [];
    var byId = {};
    for (var i = 0; i < 520; i++) {
      var g = r() < 0.52 ? GAMES[0] : r() < 0.65 ? GAMES[1] : GAMES[2];
      var cheater = r() < 0.045;
      var gray = !cheater && r() < 0.08;
      var p = cheater ? VK.clamp(r.normal(0.9, 0.09), 0.55, 0.999) : gray ? VK.clamp(r.normal(0.35, 0.15), 0.08, 0.7) : VK.clamp(Math.abs(r.normal(0, 0.05)), 0.001, 0.2);
      var action = 'none';
      var pol = VK.DEFAULT_POLICY;
      ['log', 'review', 'shadow_queue', 'kick', 'restrict'].forEach(function (a) { if (p >= pol[a]) action = a; });
      var pl = {
        id: 4100000000 + i * 7919 + r.int(0, 7000),
        name: nameFor(r),
        game: g.id,
        region: r.pick(REGIONS),
        platform: r.pick(PLATFORMS),
        created_ms: now - r.int(3, 900) * 86400000,
        last_seen_ms: now - r.int(0, 72) * 3600000 * (r() < 0.4 ? 0.02 : 1),
        matches: r.int(4, 1400),
        probability: p,
        trust: Math.round((1 - p) * 10000) / 100,
        action: action,
        cheater: cheater,
        gray: gray,
        total_flags: cheater ? r.int(6, 90) : gray ? r.int(1, 12) : r.chance(0.2) ? r.int(1, 3) : 0,
        online: r() < 0.62
      };
      players.push(pl);
      byId[pl.id] = pl;
    }
    // A few named regulars the screenshots focus on.
    players[3].name = 'VexRunner'; players[3].cheater = true; players[3].probability = 0.9712; players[3].trust = 2.88; players[3].action = 'kick'; players[3].total_flags = 41; players[3].game = 'ironfall';
    players[11].name = 'kairo_77'; players[11].cheater = false; players[11].gray = true; players[11].probability = 0.41; players[11].trust = 59; players[11].action = 'log'; players[11].total_flags = 4;
    players[27].name = 'AshenLux'; players[27].cheater = true; players[27].probability = 0.88; players[27].trust = 12; players[27].action = 'shadow_queue'; players[27].total_flags = 17;
    this.players = players;
    this.byId = byId;

    // Matches ---------------------------------------------------------------
    this.matches = [];
    var plan = [['ironfall', 'competitive', 'basalt'], ['ironfall', 'competitive', 'harbor'], ['ironfall', 'casual', 'saltworks'], ['skyreach', 'ranked', 'aerie'], ['skyreach', 'quickplay', 'basalt'], ['riftbound', 'squads', 'dunmoor']];
    var pool = players.filter(function (p) { return p.online; });
    var used = 0;
    plan.forEach(function (m, mi) {
      var roster = [];
      var size = m[0] === 'riftbound' ? 12 : 10;
      for (var k = 0; k < size; k++) {
        var src = pool[(used++) % pool.length];
        if (mi === 0 && k === 2) src = players[3];
        if (mi === 0 && k === 7) src = players[11];
        if (mi === 3 && k === 4) src = players[27];
        var nav = MAPS[m[2]].nav;
        var start = nav[(k * 3 + mi) % nav.length];
        roster.push({
          id: src.id, name: src.name, team: k < size / 2 ? 'a' : 'b',
          x: start[0] + r.range(-2, 2), y: start[1] + r.range(-2, 2), yaw: r.range(0, 360), tx: start[0], ty: start[1],
          hp: 100, alive: true, kills: r.int(0, 14), deaths: r.int(0, 12), hs: r.range(0.1, 0.45),
          cheat: src.cheater && r() < 0.8, susp: src.cheater ? r.range(0.3, 0.7) : r.range(0.0, 0.08), trust: src.trust, flags: [], ping: r.int(12, 90)
        });
      }
      self.matches.push({
        id: 'm-' + hex(r, 6), game: m[0], mode: m[1], map: m[2], region: r.pick(REGIONS),
        started_ms: now - r.int(3, 28) * 60000, round: r.int(3, 20), score: [r.int(1, 9), r.int(1, 9)],
        server: m[0].slice(0, 3) + '-' + r.pick(['eu', 'na', 'sa', 'ap']) + '-' + r.int(1, 9).toString().padStart(2, '0'),
        tick: 64, events_s: r.int(1800, 4200), players: roster, shots: [], log: []
      });
    });

    // Time series -----------------------------------------------------------
    var online = [];
    for (var q = 95; q >= 0; q--) {
      var tt = now - q * 15 * 60000;
      var h = new Date(tt).getHours() + new Date(tt).getMinutes() / 60;
      var wave = 0.55 + 0.45 * Math.sin(((h - 9) / 24) * Math.PI * 2);
      online.push({ t: tt, v: Math.round(18000 + 26000 * wave + r.normal(0, 900)) });
    }
    this.online = online;
    var dpm = [];
    var vpm = [];
    for (var mnt = 59; mnt >= 0; mnt--) {
      var base = 38 + 10 * Math.sin(mnt / 7) + r.normal(0, 5);
      if (mnt === 22 || mnt === 23) base += 46;
      dpm.push({ t: now - mnt * 60000, v: Math.max(4, Math.round(base)) });
      vpm.push({ t: now - mnt * 60000, v: Math.max(0, Math.round(base * 0.18 + r.normal(0, 1.5))) });
    }
    this.dpm = dpm;
    this.vpm = vpm;

    // Signals over 24 h (valkyr_flags_total by rule).
    var weights = { 'aim.snap': 9, 'aim.model': 7, 'aim.reaction': 6, 'movement.bhop': 8, 'network.fake_lag': 6, 'info.wallhack': 5, 'aim.trigger': 4, 'combat.fire_rate': 3, 'movement.speed': 3, 'account.smurf': 4, 'network.timescale': 2, 'info.decoy': 1.4, 'combat.through_wall': 1.2, 'economy.gain': 1.5, 'client.signal': 2.2, 'view.spin': 0.8, 'movement.fly': 0.6, 'account.alt': 1.8 };
    this.signals = VK.RULES.map(function (rule) {
      var w = weights[rule.id] || 0.3;
      return { rule: rule.id, cat: rule.cat, count: Math.round(w * r.range(380, 520)), trend: r.range(-0.3, 0.45), confirmed: r.range(0.55, 0.97) };
    }).sort(function (a, b) { return b.count - a.count; });

    // Config per game mode ---------------------------------------------------
    this.rulesByMode = {};
    this.policyByMode = {};
    GAMES.forEach(function (g) {
      g.modes.forEach(function (mode) {
        var key = g.id + ':' + mode;
        var conf = {};
        VK.RULES.forEach(function (rule) {
          var thr = rule.def;
          if (mode === 'casual' || mode === 'quickplay') thr = rule.dir === 'below' ? thr * 0.9 : thr * 1.1;
          if (mode === 'deathmatch' && rule.cat === 'aim') thr = rule.dir === 'below' ? thr * 0.92 : thr * 1.06;
          var on = !(g.id !== 'riftbound' && rule.cat === 'economy') && !(g.tiers.client === false && rule.id === 'client.signal');
          if (rule.step >= 1) thr = Math.round(thr); else thr = Math.round(thr / rule.step) * rule.step;
          conf[rule.id] = { on: on, thr: VK.clamp(thr, rule.min, rule.max) };
        });
        self.rulesByMode[key] = conf;
        var pol = JSON.parse(JSON.stringify(VK.DEFAULT_POLICY));
        if (mode === 'competitive' || mode === 'ranked') pol.ban = 0.999;
        self.policyByMode[key] = pol;
      });
    });

    // Aim model score distributions for the threshold chart.
    var clean = [];
    var cheat = [];
    for (var b = 0; b < 40; b++) {
      var x = (b + 0.5) / 40;
      clean.push(Math.exp(-Math.pow((x - 0.08) / 0.11, 2)) * 1 + Math.exp(-Math.pow((x - 0.32) / 0.16, 2)) * 0.08 + 0.0015);
      cheat.push(Math.exp(-Math.pow((x - 0.9) / 0.09, 2)) * 0.32 + Math.exp(-Math.pow((x - 0.62) / 0.14, 2)) * 0.07 + 0.001);
    }
    this.aimDist = { clean: clean, cheat: cheat };

    // Review board ----------------------------------------------------------
    var jurorNames = ['Mara Quill', 'Theo Brandt', 'Ines Kova', 'Rafael Duarte', 'Yuki Sato', 'Lena Holm', 'Omar Haddad', 'Sofia Reyes', 'Jonas Weber'];
    this.jurors = jurorNames.map(function (n, ji) {
      var acc = VK.clamp(r.normal(0.86, 0.07), 0.58, 0.98);
      return { id: ji + 1, name: n, accuracy: acc, gold: r.int(14, 80), votes: r.int(60, 640), agreement: VK.clamp(acc + r.normal(0.02, 0.04), 0.5, 0.99), weight: VK.clamp(acc * 1.05, 0.2, 1), streak: r.int(0, 31) };
    });
    var suspects = players.filter(function (p) { return p.cheater || p.gray; }).slice(0, 16);
    suspects.unshift(players[27]);
    this.cases = suspects.slice(0, 14).map(function (p, ci) {
      var rules = self.rulesFor(p).slice(0, r.int(2, 4)).map(function (x) { return x[0]; });
      var open = ci < 9;
      var votes = open ? { cheating: r.int(0, 4), clean: r.int(0, 2), unsure: r.int(0, 1) } : { cheating: r.int(3, 6), clean: r.int(0, 2), unsure: r.int(0, 1) };
      var decision = votes.cheating >= 4 ? 'Guilty' : votes.clean >= 3 ? 'NotGuilty' : 'Inconclusive';
      return {
        id: 1180 + (14 - ci), suspect: p.id, name: p.name, game: p.game, opened_ms: now - r.int(10, 60 * 30) * 60000, status: open ? 'open' : 'closed',
        rules: rules, probability: p.probability, votes: votes, jurors: 7, min_votes: 5, voted: open ? (ci > 5) : true, my_vote: null,
        priority: p.probability > 0.85 ? 'high' : p.probability > 0.6 ? 'medium' : 'low', gold: ci === 4,
        outcome: open ? null : { decision: decision, cheating_weight: votes.cheating * 0.86, clean_weight: votes.clean * 0.84, unsure: votes.unsure, votes: votes.cheating + votes.clean + votes.unsure, closed_ms: now - r.int(1, 48) * 3600000 }
      };
    });

    // Integrations, keys, team ------------------------------------------------
    var plugins = { ironfall: 'c-abi', skyreach: 'csharp', riftbound: 'godot' };
    this.servers = [];
    GAMES.forEach(function (g) {
      var n = g.id === 'ironfall' ? 7 : g.id === 'skyreach' ? 5 : 3;
      for (var si = 0; si < n; si++) {
        var reg = REGIONS[(si + g.id.length) % REGIONS.length];
        var status = si === 4 && g.id === 'ironfall' ? 'degraded' : si === 2 && g.id === 'riftbound' ? 'offline' : 'healthy';
        self.servers.push({
          id: g.id.slice(0, 3) + '-' + reg + '-' + String(si + 1).padStart(2, '0'), game: g.id, region: reg, plugin: plugins[g.id], version: si === 3 ? '0.1.0' : '0.1.1',
          events_s: status === 'offline' ? 0 : r.int(900, 5200), p95_ms: status === 'degraded' ? r.int(38, 70) : r.int(2, 9), players: status === 'offline' ? 0 : r.int(40, 640),
          last_seen_ms: status === 'offline' ? now - r.int(20, 90) * 60000 : now - r.int(1, 9) * 1000, status: status, key: g.id + '-ingest'
        });
      }
    });
    this.keys = [
      { id: 'k1', name: 'ironfall-ingest', roles: ['ingest'], prefix: 'vk_live_8f2a', created_ms: now - 140 * 86400000, last_used_ms: now - 2000, by: 'Mara Quill' },
      { id: 'k2', name: 'skyreach-ingest', roles: ['ingest'], prefix: 'vk_live_31cd', created_ms: now - 96 * 86400000, last_used_ms: now - 5000, by: 'Mara Quill' },
      { id: 'k3', name: 'riftbound-ingest', roles: ['ingest'], prefix: 'vk_live_c07e', created_ms: now - 40 * 86400000, last_used_ms: now - 41 * 60000, by: 'Theo Brandt' },
      { id: 'k4', name: 'dashboard', roles: ['read'], prefix: 'vk_live_5b19', created_ms: now - 140 * 86400000, last_used_ms: now - 60000, by: 'Mara Quill' },
      { id: 'k5', name: 'juror-1', roles: ['review'], juror: 1, prefix: 'vk_live_e4a0', created_ms: now - 80 * 86400000, last_used_ms: now - 3 * 3600000, by: 'Theo Brandt' },
      { id: 'k6', name: 'operator', roles: ['admin'], prefix: 'vk_live_0d77', created_ms: now - 140 * 86400000, last_used_ms: now - 12 * 60000, by: 'Mara Quill' },
      { id: 'k7', name: 'metrics-scraper', roles: ['read'], prefix: 'vk_live_9ab3', created_ms: now - 22 * 86400000, last_used_ms: now - 15000, by: 'Omar Haddad' }
    ];
    var roles = ['owner', 'admin', 'admin', 'moderator', 'moderator', 'reviewer', 'reviewer', 'reviewer', 'viewer'];
    this.team = jurorNames.map(function (n, ti) {
      return { id: 'u' + (ti + 1), name: n, email: n.toLowerCase().replace(/[^a-z]+/g, '.') + '@northgate.example', role: roles[ti], last_active_ms: now - r.int(1, 60 * 72) * 60000, mfa: ti !== 8 && ti !== 6, sso: ti < 6, juror: ti >= 5 ? ti + 1 : null };
    });

    // Webhooks and deliveries --------------------------------------------------
    this.webhooks = [
      { id: 'wh1', name: 'mod-alerts', kind: 'discord', url: 'http://127.0.0.1:9100/relay/discord/moderation', events: ['action', 'review.closed'], min_action: 'kick', on: true, ok: 0.998, last_ms: now - 50000, secret: true },
      { id: 'wh2', name: 'ops-channel', kind: 'slack', url: 'http://127.0.0.1:9100/relay/chat/anticheat-ops', events: ['verdict'], min_action: 'review', on: true, ok: 0.991, last_ms: now - 140000, secret: true },
      { id: 'wh3', name: 'backend-enforcer', kind: 'http', url: 'http://10.0.4.12:8088/valkyr/events', events: ['verdict', 'action', 'review.closed'], min_action: 'log', on: true, ok: 0.964, last_ms: now - 9000, secret: true },
      { id: 'wh4', name: 'data-lake', kind: 'http', url: 'http://10.0.9.40:7000/ingest/valkyr', events: ['verdict'], min_action: 'none', on: false, ok: 1, last_ms: now - 6 * 86400000, secret: true }
    ];
    this.deliveries = [];
    for (var d = 0; d < 48; d++) {
      var hook = self.webhooks[r.int(0, 2)];
      var code = r() < 0.92 ? 200 : r() < 0.5 ? 503 : r() < 0.5 ? 429 : 404;
      self.deliveries.push({ id: 'dlv_' + hex(r, 32), hook: hook.id, event: r.pick(hook.events), code: code, attempts: code === 200 ? (r() < 0.9 ? 1 : 2) : r.int(2, 6), latency_ms: r.int(18, 240), at_ms: now - d * r.int(20, 160) * 1000 });
    }

    // Bans and appeals --------------------------------------------------------
    var moderators = ['system', 'system', 'system', 'Theo Brandt', 'Ines Kova', 'Rafael Duarte', 'review board'];
    var flagged = players.filter(function (p) { return p.cheater || p.gray; });
    this.bans = [];
    for (var bi = 0; bi < 150; bi++) {
      var bp = flagged[bi % flagged.length];
      if (bi > flagged.length) bp = players[(bi * 37) % players.length];
      var act = bi % 9 === 0 ? 'ban' : r.pick(['restrict', 'restrict', 'kick', 'shadow_queue', 'ban']);
      var at = now - r.int(5, 60 * 24 * 60) * 60000;
      var expires = act === 'ban' ? null : act === 'restrict' ? at + 1440 * 60000 * r.int(1, 14) : act === 'shadow_queue' ? at + 86400000 * r.int(3, 30) : at;
      var rl = self.rulesFor(bp).slice(0, 2).map(function (x) { return x[0]; });
      if (!rl.length) rl = ['aim.snap'];
      var status = act === 'kick' ? 'expired' : expires && expires < now ? 'expired' : r() < 0.06 ? 'revoked' : 'active';
      self.bans.push({ id: 'b' + (9000 + bi), player: bp.id, name: bp.name, game: bp.game, action: act, rules: rl, p: bp.probability, reason: act + ': probability ' + bp.probability.toFixed(3) + ' from ' + rl.length + ' rule(s) (' + rl.join(', ') + ')', by: r.pick(moderators), at_ms: at, expires_ms: expires, status: status });
    }
    this.bans.sort(function (a, b) { return b.at_ms - a.at_ms; });
    var appealTexts = [
      'I was playing on a new mouse with very high DPI, that is why my flicks looked fast. I can send a video of my setup.',
      'My little brother used my account over the weekend. I changed my password and enabled two factor.',
      'I never used any software. My internet was unstable that day, maybe that caused the lag spikes.',
      'This is a mistake, I have played for three years with no issues. Please review the replay.',
      'I bought this account from a friend, I did not know it was linked to a banned one.',
      'The ban says movement speed but I was using the jump pad on Basalt, it launches you fast.',
      'I admit I used a macro for the fire rate. It was a mistake and I will not do it again.',
      'My PC had malware that I removed, I think it injected something into the game.',
      'I was on a cloud gaming service with input lag compensation turned on.'
    ];
    this.appeals = appealTexts.map(function (text, ai) {
      var ban = self.bans.filter(function (b) { return b.action !== 'kick'; })[ai * 3];
      ban.status = ai < 6 ? 'appealing' : ban.status;
      return { id: 'ap' + (300 + ai), ban: ban.id, player: ban.player, name: ban.name, game: ban.game, action: ban.action, rules: ban.rules, p: ban.p, text: text, at_ms: ban.at_ms + r.int(1, 48) * 3600000, status: ai < 6 ? 'pending' : ai === 6 ? 'denied' : 'accepted' };
    });

    // Audit log ----------------------------------------------------------------
    var acts = [
      ['player.clear', 'player:'], ['review.case.open', 'case:'], ['review.vote', 'case:'], ['review.close', 'case:'], ['ban.create', 'player:'], ['ban.revoke', 'player:'],
      ['appeal.accept', 'appeal:'], ['appeal.deny', 'appeal:'], ['rule.update', 'rule:'], ['policy.update', 'mode:'], ['key.create', 'key:'], ['key.revoke', 'key:'],
      ['webhook.test', 'webhook:'], ['webhook.update', 'webhook:'], ['member.invite', 'user:'], ['session.login', 'user:'], ['settings.update', 'settings:'], ['export.create', 'export:']
    ];
    this.audit = [];
    for (var ai2 = 0; ai2 < 90; ai2++) {
      var a = r.pick(acts);
      var target = a[1] + (a[1] === 'player:' ? r.pick(players).id : a[1] === 'case:' ? r.int(1160, 1194) : a[1] === 'rule:' ? r.pick(VK.RULES).id : a[1] === 'mode:' ? 'ironfall:competitive' : a[1] === 'key:' ? r.pick(self.keys).name : a[1] === 'webhook:' ? r.pick(self.webhooks).name : a[1] === 'user:' ? r.pick(self.team).email : a[1] === 'appeal:' ? 'ap' + r.int(290, 308) : a[1] === 'settings:' ? 'retention' : 'bans.csv');
      var actor = a[0] === 'review.close' || a[0] === 'review.case.open' ? r.pick(['system', 'Theo Brandt']) : r.pick(['Mara Quill', 'Theo Brandt', 'Ines Kova', 'Rafael Duarte', 'system']);
      var detail = { 'player.clear': 'trust reset after accepted appeal', 'review.case.open': 'opened from verdict review threshold', 'review.vote': 'vote recorded', 'review.close': 'decision Guilty, weight 4.31 to 0.84', 'ban.create': 'restrict 1440 min', 'ban.revoke': 'revoked after appeal', 'appeal.accept': 'evidence explained by jump pad', 'appeal.deny': 'replay confirms snaps', 'rule.update': 'threshold 4 to 5', 'policy.update': 'kick 0.97 to 0.975', 'key.create': 'roles ingest', 'key.revoke': 'rotated', 'webhook.test': 'HTTP 200 in 84 ms', 'webhook.update': 'events verdict, action', 'member.invite': 'role reviewer', 'session.login': 'sso, mfa ok', 'settings.update': 'telemetry 30 to 21 days', 'export.create': '150 rows' }[a[0]];
      self.audit.push({ at_ms: now - ai2 * r.int(3, 50) * 60000 - r.int(0, 59000), actor: actor, action: a[0], target: target, detail: detail });
    }

    this.settings = {
      retention: { telemetry: 30, evidence: 365, replays: 14, audit: 730, verdicts: 180 },
      privacy: { pseudonymize: true, hash_ip: true, linked_visibility: 'admin', redact_names: false, consent_banner: true },
      export: { format: 'json' }
    };

    this.alerts = [];
    for (var al = 0; al < 14; al++) this.alerts.push(this.makeAlert(now - al * r.int(30, 240) * 1000));
    this.alertSeq = 100;
  }

  Demo.prototype.rulesFor = function (p) {
    var r = VK.rng(p.id);
    var pool = p.cheater ? ['aim.snap', 'aim.model', 'aim.reaction', 'aim.trigger', 'info.wallhack', 'combat.silent_aim', 'movement.bhop', 'network.fake_lag'] : ['movement.bhop', 'aim.reaction', 'network.fake_lag', 'account.smurf', 'aim.snap'];
    var n = p.cheater ? r.int(3, 5) : p.gray ? r.int(1, 3) : r.int(0, 1);
    var picked = [];
    while (picked.length < n) {
      var id = r.pick(pool);
      if (picked.indexOf(id) < 0) picked.push(id);
    }
    var now = this.now;
    return picked.map(function (id, i) {
      return [id, { llr: Math.round(((p.cheater ? 3.4 : 1.2) - i * 0.5 + r.range(-0.3, 0.6)) * 100) / 100, count: r.int(1, p.cheater ? 14 : 3), last_ms: now - r.int(1, 600) * 60000 }];
    }).sort(function (a, b) { return b[1].llr - a[1].llr; });
  };

  Demo.prototype.makeAlert = function (at) {
    var r = this.r;
    var p = r() < 0.7 ? r.pick(this.players.filter(function (x) { return x.cheater || x.gray; })) : r.pick(this.players);
    var rules = this.rulesFor(p);
    var rule = rules.length ? rules[0][0] : 'aim.snap';
    var kinds = p.cheater ? ['action', 'verdict', 'verdict', 'review'] : ['verdict', 'verdict', 'system'];
    var kind = r.pick(kinds);
    var action = kind === 'action' ? r.pick(['kick', 'restrict', 'shadow_queue']) : kind === 'review' ? 'review' : p.action === 'none' ? 'log' : p.action;
    var sys = kind === 'system' ? r.pick(['webhook_retry', 'server_degraded', 'model_reloaded']) : null;
    return { id: 'al' + Math.round(at) + r.int(0, 999), at_ms: at, kind: kind, action: action, player: p.id, name: p.name, game: p.game, rule: rule, p: p.probability, sys: sys };
  };

  // Full profile, built on demand and cached.
  Demo.prototype.profile = function (id) {
    var p = this.byId[id];
    if (!p) return null;
    if (p._profile) return p._profile;
    var r = VK.rng(p.id + 1);
    var now = this.now;
    var self = this;
    var rules = this.rulesFor(p);
    var history = [];
    var trust = p.cheater ? 96 : 99;
    for (var d = 29; d >= 0; d--) {
      if (p.cheater) trust = d > 9 ? VK.clamp(trust + r.normal(-0.6, 1.2), 70, 100) : VK.clamp(trust - r.range(4, 14), p.trust, 100);
      else if (p.gray) trust = VK.clamp(trust + r.normal(-1.4, 3.2), p.trust - 5, 100);
      else trust = VK.clamp(trust + r.normal(0.1, 0.7), 85, 100);
      history.push({ t: now - d * 86400000, v: Math.round(trust * 10) / 10 });
    }
    history[history.length - 1].v = p.trust;
    var aim = [];
    for (var m = 0; m < 24; m++) {
      var s = p.cheater ? (m > 13 ? VK.clamp(r.normal(0.88, 0.08), 0.4, 0.99) : VK.clamp(r.normal(0.22, 0.12), 0.01, 0.6)) : VK.clamp(Math.abs(r.normal(p.gray ? 0.3 : 0.08, 0.09)), 0.005, 0.7);
      aim.push({ t: now - (23 - m) * 31 * 3600000, v: Math.round(s * 1000) / 1000, match: 'm-' + (r() * 1e8 >>> 0).toString(16).slice(0, 6) });
    }
    var flags = [];
    rules.forEach(function (x) {
      var rule = VK.RULE[x[0]];
      for (var c = 0; c < Math.min(x[1].count, 3); c++) {
        var strength = p.cheater ? r.range(0.3, 1) : r.range(0, 0.25);
        var v = firingValue(rule, strength, r);
        var t = x[1].last_ms - c * r.int(2, 90) * 60000;
        flags.push({ rule: rule.id, category: rule.cat, player: p.id, server_time_ms: t, severity: Math.round(VK.clamp(0.35 + strength * 0.6, 0, 1) * 100) / 100, summary: summary(rule, v, rule.def), evidence: [{ name: evidenceName(rule), observed: Math.round(v * 1000) / 1000, limit: rule.def, unit: rule.unit }] });
      }
    });
    flags.sort(function (a, b) { return b.server_time_ms - a.server_time_ms; });
    var linked = [];
    var nLinked = p.cheater ? r.int(2, 4) : r.int(0, 2);
    var kinds = ['hardware', 'payment', 'network', 'device', 'friend_graph'];
    for (var l = 0; l < nLinked; l++) {
      var other = r.pick(this.players);
      linked.push({ kind: kinds[l % kinds.length], player: other.id, name: other.name, confidence: Math.round(r.range(p.cheater ? 0.7 : 0.4, 0.99) * 100) / 100, hash: 'sha256:' + (r() * 1e16).toString(16).slice(0, 12), status: other.cheater ? 'restricted' : 'clean', since_ms: now - r.int(1, 300) * 86400000 });
    }
    var replays = [];
    var nRep = p.cheater ? 4 : p.gray ? 2 : 1;
    for (var rp = 0; rp < nRep; rp++) {
      var rr = rules[rp % Math.max(1, rules.length)];
      replays.push({ id: 'rp-' + (r() * 1e8 >>> 0).toString(16), match: aim[aim.length - 1 - rp].match, map: r.pick(['basalt', 'harbor', 'saltworks', 'aerie']), at_ms: now - rp * r.int(2, 30) * 3600000 - r.int(60, 3000) * 1000, dur_ms: 6000, rule: rr ? rr[0] : 'aim.snap', cheat: p.cheater, seed: p.id + rp * 13 });
    }
    var events = [
      { at_ms: now - 30 * 86400000 + 3600000, kind: 'created', actor: 'system', text: 'account_seen' }
    ];
    if (p.total_flags) events.push({ at_ms: now - 9 * 86400000, kind: 'flag', actor: 'system', text: 'first_flag', rule: rules.length ? rules[rules.length - 1][0] : 'aim.snap' });
    if (p.action !== 'none') events.push({ at_ms: now - 2 * 86400000, kind: 'verdict', actor: 'system', text: 'verdict', action: p.action });
    if (p.cheater) events.push({ at_ms: now - 26 * 3600000, kind: 'review', actor: 'system', text: 'sent_review' });
    events.reverse();
    p._profile = {
      player: p, report: { player: p.id, probability: p.probability, trust: p.trust, action: p.action, reason: p.action === 'none' ? 'none: probability ' + p.probability.toFixed(3) : p.action + ': probability ' + p.probability.toFixed(3) + ' from ' + rules.length + ' rule(s) (' + rules.map(function (x) { return x[0]; }).join(', ') + ')', rules: rules, total_flags: p.total_flags },
      history: history, aim: aim, flags: flags, linked: linked, replays: replays, events: events,
      features: VK.AIM_FEATURES.map(function (f) { return { name: f, value: Math.round(r.range(-0.4, p.cheater ? 2.4 : 0.6) * 100) / 100 }; }).sort(function (a, b) { return Math.abs(b.value) - Math.abs(a.value); })
    };
    void self;
    return p._profile;
  };

  // Aim trace of one replay: view and target angles over time.
  Demo.prototype.replay = function (rep) {
    if (rep._frames) return rep._frames;
    var r = VK.rng(rep.seed);
    var frames = [];
    var n = 180;
    var yaw = 0;
    var pitch = 0;
    var snaps = rep.cheat ? [38, 92, 141] : [];
    for (var i = 0; i < n; i++) {
      var t = i / 30;
      var tyaw = 18 * Math.sin(t * 0.9 + 0.6) + 9 * Math.sin(t * 2.3) + (i > 60 ? -22 : 0) + (i > 120 ? 30 : 0);
      var tpitch = 2.4 * Math.sin(t * 1.3) - 1;
      var near = snaps.some(function (s) { return i >= s && i < s + 2; });
      if (rep.cheat && near) {
        yaw = tyaw + r.normal(0, 0.15);
        pitch = tpitch + 0.6 + r.normal(0, 0.05);
      } else {
        var lag = rep.cheat ? 0.12 : 0.16;
        yaw += (tyaw - yaw) * lag + r.normal(0, 0.45);
        pitch += (tpitch + 0.4 - pitch) * lag + r.normal(0, 0.12);
      }
      var err = Math.sqrt(Math.pow(yaw - tyaw, 2) + Math.pow(pitch - tpitch - 0.6, 2));
      var shot = rep.cheat ? snaps.some(function (s) { return i === s + 2; }) || (err < 1.2 && r() < 0.05) : err < 2.2 && r() < 0.06;
      frames.push({ t: Math.round(t * 1000), yaw: yaw, pitch: pitch, tyaw: tyaw, tpitch: tpitch, err: err, on: err < 1.6, shot: shot, snap: rep.cheat && snaps.indexOf(i) >= 0 });
    }
    rep._frames = frames;
    return frames;
  };

  // Advances the live simulation by dt seconds.
  Demo.prototype.tick = function (dt) {
    var r = this.r;
    var now = Date.now();
    var self = this;
    var newAlerts = [];
    this.matches.forEach(function (m) {
      var layout = MAPS[m.map];
      m.shots = m.shots.filter(function (s) { return now - s.at < 700; });
      m.players.forEach(function (pl) {
        if (!pl.alive) {
          if (r() < 0.25) { pl.alive = true; pl.hp = 100; var sp = r.pick(layout.nav); pl.x = sp[0]; pl.y = sp[1]; }
          return;
        }
        var dx = pl.tx - pl.x;
        var dy = pl.ty - pl.y;
        var dist = Math.sqrt(dx * dx + dy * dy);
        if (dist < 2) {
          var nxt = r.pick(layout.nav);
          pl.tx = nxt[0] + r.range(-3, 3);
          pl.ty = nxt[1] + r.range(-3, 3);
        } else {
          var sp2 = (pl.cheat ? 7 : 5.5) * dt * r.range(0.6, 1.2);
          pl.x += (dx / dist) * Math.min(sp2, dist);
          pl.y += (dy / dist) * Math.min(sp2, dist);
          pl.yaw = (Math.atan2(dy, dx) * 180) / Math.PI;
        }
        var drift = pl.cheat ? r.range(-0.03, 0.06) : r.range(-0.03, 0.022);
        pl.susp = VK.clamp(pl.susp + drift * dt, 0, 0.995);
        if (pl.cheat && r() < 0.05 * dt) {
          var rid = r.pick(['aim.snap', 'aim.model', 'info.wallhack', 'aim.reaction']);
          pl.flags = [rid].concat(pl.flags).slice(0, 4);
          pl.susp = VK.clamp(pl.susp + 0.12, 0, 0.995);
          m.log = [{ at: now, kind: 'flag', name: pl.name, id: pl.id, rule: rid }].concat(m.log).slice(0, 30);
          if (pl.susp > 0.85 && r() < 0.5) newAlerts.push({ id: 'al' + now + pl.id, at_ms: now, kind: 'verdict', action: pl.susp > 0.97 ? 'kick' : 'shadow_queue', player: pl.id, name: pl.name, game: m.game, rule: rid, p: pl.susp });
        }
      });
      // Gunfights between nearby enemies.
      if (r() < 0.9 * dt) {
        var alive = m.players.filter(function (x) { return x.alive; });
        var a = r.pick(alive);
        var foes = alive.filter(function (x) { return x.team !== a.team; });
        if (a && foes.length) {
          foes.sort(function (u, v) { return (Math.pow(u.x - a.x, 2) + Math.pow(u.y - a.y, 2)) - (Math.pow(v.x - a.x, 2) + Math.pow(v.y - a.y, 2)); });
          var b = foes[0];
          var shooter = a.cheat || r() < 0.5 ? a : b;
          var target = shooter === a ? b : a;
          m.shots.push({ x1: shooter.x, y1: shooter.y, x2: target.x, y2: target.y, at: now });
          target.hp -= shooter.cheat ? 100 : r.int(20, 60);
          if (target.hp <= 0) {
            target.alive = false;
            target.deaths++;
            shooter.kills++;
            if (shooter.team === 'a') m.score[0] += r() < 0.15 ? 1 : 0; else m.score[1] += r() < 0.15 ? 1 : 0;
            m.log = [{ at: now, kind: 'kill', name: shooter.name, id: shooter.id, victim: target.name }].concat(m.log).slice(0, 30);
          }
        }
      }
      m.events_s = Math.round(VK.clamp(m.events_s + r.normal(0, 120), 1200, 5200));
    });
    // Overview counters.
    var last = this.dpm[this.dpm.length - 1];
    if (now - last.t >= 60000) {
      this.dpm = this.dpm.slice(1).concat([{ t: now, v: Math.round(VK.clamp(r.normal(42, 8), 8, 120)) }]);
      this.vpm = this.vpm.slice(1).concat([{ t: now, v: Math.round(VK.clamp(r.normal(7, 2), 0, 30)) }]);
    } else {
      last.v = Math.max(1, Math.round(last.v + r.normal(0.6, 1.4)));
      this.dpm = this.dpm.slice();
    }
    var lo = this.online[this.online.length - 1];
    lo.v = Math.round(lo.v + r.normal(0, 60));
    this.online = this.online.slice();
    if (r() < 0.35 * dt) newAlerts.push(this.makeAlert(now));
    if (newAlerts.length) this.alerts = newAlerts.concat(this.alerts).slice(0, 24);
    this.signals[r.int(0, 5)].count += r.int(0, 3);
    void self;
  };

  VK.Demo = Demo;
  VK.MAPS = MAPS;
  VK.GAMES = GAMES;
})();
