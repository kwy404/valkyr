/* valkyr landing: the hall of judgement.
   Two canvases. The hero draws the witness, the valkyr mark made of blades
   with an eye whose pupil is the blade, over a floor where players walk and
   verdicts fall. The trial runs a small simulation of the trust ledger: each
   signal adds log odds to a player's evidence, evidence decays, and actions
   follow the default thresholds of valkyr.toml (review 0.6, shadow queue
   0.85, kick 0.97). Strings come from the page; nothing here is text.
   Both stop drawing when off screen, and with reduced motion they draw one
   still frame and wait for the visitor. */
(function () {
  'use strict';

  var doc = document;
  var root = doc.documentElement;
  var reduced = !!(window.matchMedia && matchMedia('(prefers-reduced-motion: reduce)').matches);

  // ------------------------------------------------------------ helpers

  function fmt(s, vars) {
    return String(s).replace(/\{(\w+)\}/g, function (m, k) {
      return vars[k] != null ? vars[k] : m;
    });
  }
  function clamp(x, a, b) {
    return x < a ? a : x > b ? b : x;
  }
  function sigmoid(x) {
    return 1 / (1 + Math.exp(-x));
  }
  // Small seeded generator, so the still frames are the same on every visit.
  function rng(seed) {
    var a = seed >>> 0;
    return function () {
      a = (a + 0x6d2b79f5) >>> 0;
      var t = a;
      t = Math.imul(t ^ (t >>> 15), t | 1);
      t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
  }
  function readJson(el) {
    try {
      return JSON.parse(el.textContent);
    } catch (e) {
      return {};
    }
  }
  function palette(el) {
    var cs = getComputedStyle(el);
    var g = function (n) {
      return cs.getPropertyValue(n).trim();
    };
    return {
      dark: root.getAttribute('data-theme') !== 'light',
      sky0: g('--c-sky0'),
      sky1: g('--c-sky1'),
      sky2: g('--c-sky2'),
      floor0: g('--c-floor0'),
      floor1: g('--c-floor1'),
      sun: g('--c-sun'),
      ring: g('--c-ring'),
      wing: g('--c-wing'),
      blade: g('--c-blade'),
      iris: g('--c-iris'),
      line: g('--c-line'),
      fig: g('--c-fig'),
      shadow: g('--c-shadow'),
      guilty: g('--c-guilty'),
      beam: g('--c-beam'),
      text: g('--c-text'),
      mono: g('--c-mono') || 'monospace',
    };
  }
  // Sizes a canvas to its box at the device pixel ratio (capped at 2).
  function fitCanvas(cv) {
    var r = cv.getBoundingClientRect();
    var dpr = Math.min(2, window.devicePixelRatio || 1);
    var w = Math.max(1, Math.round(r.width));
    var h = Math.max(1, Math.round(r.height));
    if (cv.width !== Math.round(w * dpr) || cv.height !== Math.round(h * dpr)) {
      cv.width = Math.round(w * dpr);
      cv.height = Math.round(h * dpr);
    }
    var ctx = cv.getContext('2d');
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    return { ctx: ctx, w: w, h: h };
  }
  // Runs a frame loop only while the element is on screen and the tab visible.
  function loop(el, frame) {
    var on = false;
    var raf = 0;
    var last = 0;
    var visible = true;
    function tick(now) {
      raf = 0;
      if (!on || !visible) return;
      var dt = last ? Math.min(0.05, (now - last) / 1000) : 0.016;
      last = now;
      frame(dt, now / 1000);
      raf = requestAnimationFrame(tick);
    }
    function start() {
      if (!raf && on && visible) {
        last = 0;
        raf = requestAnimationFrame(tick);
      }
    }
    if ('IntersectionObserver' in window) {
      new IntersectionObserver(function (es) {
        on = es[0].isIntersecting;
        start();
      }).observe(el);
    } else {
      on = true;
    }
    doc.addEventListener('visibilitychange', function () {
      visible = !doc.hidden;
      start();
    });
    start();
    return { kick: start };
  }
  function onTheme(fn) {
    new MutationObserver(fn).observe(root, { attributes: true, attributeFilter: ['data-theme'] });
  }

  // The mark on its 64 unit grid (site/brand/BRAND.md).
  var WING_L = [
    [2, 4],
    [26, 15],
    [26, 35],
    [32, 47],
    [32, 60],
  ];
  var BLADE = [
    [29, 4],
    [35, 4],
    [35, 34.5],
    [32, 40.5],
    [29, 34.5],
  ];

  function poly(ctx, pts, ox, oy, u, mirror) {
    ctx.beginPath();
    for (var i = 0; i < pts.length; i++) {
      var x = mirror ? 64 - pts[i][0] : pts[i][0];
      var X = ox + x * u;
      var Y = oy + pts[i][1] * u;
      if (i) ctx.lineTo(X, Y);
      else ctx.moveTo(X, Y);
    }
    ctx.closePath();
  }

  // One wing as a fan of blades from the V point to the leading edge. Each
  // blade breathes a little; `open` spreads the fan when the visitor scrolls.
  function wingBlades(ctx, ox, oy, u, mirror, time, open, color, alpha) {
    var n = 19;
    var bx = 32;
    var by = 60;
    var s = mirror ? -1 : 1;
    ctx.save();
    poly(ctx, WING_L, ox, oy, u, mirror);
    ctx.clip();
    for (var i = 0; i < n; i++) {
      var k0 = i / n;
      var k1 = (i + 0.78) / n;
      // Leading edge from (2,4) to (26,15), then down the inner edge to (26,35).
      var e = function (k) {
        if (k < 0.72) {
          var q = k / 0.72;
          return [2 + 24 * q, 4 + 11 * q];
        }
        var r = (k - 0.72) / 0.28;
        return [26, 15 + 20 * r];
      };
      var a = e(k0);
      var b = e(k1);
      var breathe = 1 + 0.035 * Math.sin(time * 0.9 + i * 0.55) + open * 0.25;
      var ax = bx + (a[0] - bx) * breathe;
      var ay = by + (a[1] - by) * breathe;
      var cx = bx + (b[0] - bx) * breathe;
      var cy = by + (b[1] - by) * breathe;
      var px = function (x) {
        return ox + (mirror ? 64 - x : x) * u;
      };
      ctx.beginPath();
      ctx.moveTo(px(bx - s * 0.2), oy + (by - 1.5) * u);
      ctx.lineTo(px(ax), oy + ay * u);
      ctx.lineTo(px(cx), oy + cy * u);
      ctx.closePath();
      ctx.globalAlpha = alpha * (0.62 + 0.38 * Math.abs(Math.sin(i * 1.7 + 0.4)));
      ctx.fillStyle = color;
      ctx.fill();
    }
    ctx.restore();
    ctx.globalAlpha = 1;
  }

  // ------------------------------------------------------------ hero

  function hero(sec) {
    var cv = sec.querySelector('.hh-canvas');
    var copy = sec.querySelector('.hh-copy');
    if (!cv || !copy) return;
    var S = readJson(sec.querySelector('.hh-strings') || doc.createElement('i'));
    var P = palette(sec);
    var rand = rng(7);
    var pointer = { x: 0.5, y: 0.3, has: false, sx: -1e4, sy: -1e4 };
    var scroll = 0;
    var t = 0;
    var echo = 0;
    var size = { w: 0, h: 0 };
    var g = null; // geometry
    var figs = [];
    var tags = [];
    var beams = [];
    var dust = [];
    var nextTrial = reduced ? 0 : 2.5;
    var RULES = [
      ['aim.snap', 1.5],
      ['aim.model', 1.1],
      ['movement.speed', 1.0],
      ['network.timescale', 1.3],
      ['info.decoy', 1.7],
      ['movement.teleport', 1.6],
    ];

    function spawn(z) {
      return {
        x: (rand() * 2 - 1) * 3,
        z: z || 1.5 + rand() * 6,
        tx: 0,
        tz: 0,
        v: 0.12 + rand() * 0.12,
        ph: rand() * 6.28,
        L: -4.2,
        guilty: false,
        rule: null,
        next: 0,
        fade: z ? 0 : 1,
        gone: false,
        id: 1 + Math.floor(rand() * 98),
      };
    }
    function retarget(f) {
      f.tx = (rand() * 2 - 1) * 3.2;
      f.tz = 1.5 + rand() * 6;
    }
    var stars = [];
    for (var si = 0; si < 140; si++) stars.push([rand(), Math.pow(rand(), 1.4) * 0.92, 0.15 + rand() * 0.5]);
    for (var i = 0; i < 22; i++) {
      var f = spawn();
      retarget(f);
      figs.push(f);
    }

    function layout() {
      var c = fitCanvas(cv);
      size = c;
      var w = c.w;
      var h = c.h;
      var top = copy.offsetTop;
      var head = 76;
      var yh = top - 8;
      var avail = yh + 10 - head;
      var u = Math.max(2.2, Math.min(avail / 57, (w * 0.5) / 60));
      var ox = w / 2 - 32 * u;
      var oy = yh + 10 - 60 * u;
      g = { w: w, h: h, yh: yh, u: u, ox: ox, oy: oy, ex: w / 2, ey: oy + 22 * u, fh: h - yh };
    }

    function proj(x, z) {
      var p = (pointer.x - 0.5) * 18 * (1 - scroll);
      return { x: g.w / 2 + p / z + (x * g.w * 0.42) / z, y: g.yh + (g.fh * 0.92) / z, s: 1 / z };
    }

    function trialStart() {
      var pool = figs.filter(function (f) {
        return !f.guilty && !f.gone && f.fade >= 1 && f.z > 1.8 && f.z < 5 && Math.abs(f.x / f.z) > 0.9 && Math.abs(f.x / f.z) < 1.12;
      });
      if (!pool.length) return;
      var f = pool[Math.floor(rand() * pool.length)];
      f.guilty = true;
      f.rule = RULES[Math.floor(rand() * RULES.length)];
      f.next = 0.4;
    }

    function verdict(f) {
      var p = proj(f.x, f.z);
      beams.push({ f: f, x: p.x, y: p.y, life: 0, max: 1.6 });
      for (var k = 0; k < 26; k++) dust.push({ x: p.x + (rand() - 0.5) * 14 * p.s * 2, y: p.y - rand() * 40 * p.s * 3, vy: -(20 + rand() * 50), vx: (rand() - 0.5) * 16, life: 0, max: 1.2 + rand() * 1.2 });
      f.gone = true;
    }

    function step(dt) {
      t += dt;
      echo = (echo + dt * 0.06) % 1;
      nextTrial -= dt;
      var guilty = figs.some(function (f) {
        return f.guilty && !f.gone;
      });
      if (nextTrial <= 0 && !guilty) {
        trialStart();
        nextTrial = 6 + rand() * 3;
      }
      figs.forEach(function (f, i) {
        if (f.gone) {
          f.fade -= dt * 1.2;
          if (f.fade <= -1.5) {
            var n = spawn(7.5);
            retarget(n);
            figs[i] = n;
          }
          return;
        }
        if (f.fade < 1) f.fade = Math.min(1, f.fade + dt * 0.5);
        var dx = f.tx - f.x;
        var dz = f.tz - f.z;
        var d = Math.sqrt(dx * dx + dz * dz);
        var v = f.v * (f.guilty && f.rule[0] === 'movement.speed' ? 2.6 : 1);
        if (d < 0.05) retarget(f);
        else {
          f.x += (dx / d) * v * dt;
          f.z += (dz / d) * v * dt;
        }
        f.ph += dt * 6 * v;
        if (f.guilty) {
          f.next -= dt;
          if (f.next <= 0) {
            f.L += f.rule[1] * (0.8 + rand() * 0.4);
            f.next = 0.75 + rand() * 0.4;
            tags.push({ f: f, text: f.rule[0], y: 0, life: 0, max: 1.8, hot: true });
            if (f.rule[0] === 'movement.teleport') {
              f.x = clamp(f.x + (rand() - 0.5) * 1.6, -3, 3);
            }
            if (sigmoid(f.L) >= 0.97) verdict(f);
          }
        } else if (rand() < dt * 0.02) {
          // A lag spike on an honest player: one weak flag that fades and decides nothing.
          tags.push({ f: f, text: 'movement.speed', y: 0, life: 0, max: 1.6, hot: false });
        }
        f.L = -4.2 + (f.L + 4.2) * Math.exp(-dt / 40);
      });
      tags = tags.filter(function (x) {
        x.life += dt;
        return x.life < x.max;
      });
      beams = beams.filter(function (b) {
        b.life += dt;
        return b.life < b.max;
      });
      dust = dust.filter(function (d) {
        d.life += dt;
        d.x += d.vx * dt;
        d.y += d.vy * dt;
        d.vy -= 18 * dt;
        return d.life < d.max;
      });
    }

    function draw() {
      if (!g) return;
      var ctx = size.ctx;
      var w = g.w;
      var h = g.h;
      var u = g.u * (1 + scroll * 0.18);
      var ox = w / 2 - 32 * u;
      var oy = g.oy - scroll * g.u * 10;
      var ex = w / 2;
      var ey = oy + 22 * u;
      ctx.clearRect(0, 0, w, h);

      // Sky and floor.
      var sky = ctx.createLinearGradient(0, 0, 0, g.yh);
      sky.addColorStop(0, P.sky0);
      sky.addColorStop(0.7, P.sky1);
      sky.addColorStop(1, P.sky2);
      ctx.fillStyle = sky;
      ctx.fillRect(0, 0, w, g.yh + 1);
      var fl = ctx.createLinearGradient(0, g.yh, 0, h);
      fl.addColorStop(0, P.floor0);
      fl.addColorStop(1, P.floor1);
      ctx.fillStyle = fl;
      ctx.fillRect(0, g.yh, w, h - g.yh);

      // Night sky: a fixed field of faint stars.
      if (P.dark) {
        ctx.fillStyle = P.text;
        for (var st = 0; st < stars.length; st++) {
          var sx = stars[st][0] * w;
          var sy = stars[st][1] * g.yh;
          ctx.globalAlpha = stars[st][2] * (0.6 + 0.4 * Math.sin(t * 0.8 + st));
          ctx.fillRect(sx, sy, 1.2, 1.2);
        }
        ctx.globalAlpha = 1;
      }

      // The sun behind the witness: a corona at night, a pale disc at noon.
      var R = 31 * u;
      var halo = ctx.createRadialGradient(ex, ey, R * 0.2, ex, ey, R * 2.4);
      halo.addColorStop(0, P.sun);
      halo.addColorStop(0.42, P.sun);
      halo.addColorStop(1, 'rgba(0,0,0,0)');
      ctx.save();
      ctx.beginPath();
      ctx.rect(0, 0, w, g.yh);
      ctx.clip();
      ctx.globalAlpha = P.dark ? 0.5 : 0.75;
      ctx.fillStyle = halo;
      ctx.fillRect(ex - R * 2.5, ey - R * 2.5, R * 5, R * 5);
      ctx.globalAlpha = 1;
      ctx.beginPath();
      ctx.arc(ex, ey, R, 0, Math.PI * 2);
      ctx.fillStyle = P.dark ? P.sky0 : P.sky2;
      ctx.fill();
      ctx.lineWidth = 1.2;
      ctx.strokeStyle = P.ring;
      ctx.stroke();
      ctx.beginPath();
      ctx.arc(ex, ey, R * 1.08, 0, Math.PI * 2);
      ctx.globalAlpha = 0.4;
      ctx.stroke();
      ctx.globalAlpha = 1;

      // Echoes of the V, expanding into the sky and sinking under the horizon.
      for (var k = 0; k < 6; k++) {
        var s = 1.25 + ((k + echo * 6) % 6) * 0.62;
        var a = 0.32 * (1 - (s - 1.25) / 3.7);
        if (a <= 0) continue;
        ctx.beginPath();
        ctx.moveTo(ex + (2 - 32) * u * s, ey + (4 - 22) * u * s);
        ctx.lineTo(ex, ey + (60 - 22) * u * s);
        ctx.lineTo(ex + (62 - 32) * u * s, ey + (4 - 22) * u * s);
        ctx.globalAlpha = a;
        ctx.strokeStyle = P.ring;
        ctx.lineWidth = 1;
        ctx.stroke();
      }
      ctx.globalAlpha = 1;
      ctx.restore();

      // Floor: lines to the vanishing point and depth bands.
      var vpx = w / 2 + (pointer.x - 0.5) * 30 * (1 - scroll);
      ctx.save();
      ctx.beginPath();
      ctx.rect(0, g.yh, w, h - g.yh);
      ctx.clip();
      ctx.strokeStyle = P.line;
      ctx.lineWidth = 1;
      for (var r = -24; r <= 24; r++) {
        ctx.beginPath();
        ctx.moveTo(vpx, g.yh);
        ctx.lineTo(vpx + r * w * 0.11, h + 40);
        ctx.stroke();
      }
      for (var z = 1; z < 40; z *= 1.32) {
        var y = g.yh + (g.fh * 0.92) / z;
        ctx.globalAlpha = clamp(1.4 / z, 0.08, 1);
        ctx.beginPath();
        ctx.moveTo(0, y);
        ctx.lineTo(w, y);
        ctx.stroke();
      }
      ctx.globalAlpha = 1;
      // The witness mirrored in the polished floor, squashed towards the viewer.
      ctx.translate(0, g.yh);
      ctx.scale(1, -0.32);
      ctx.translate(0, -g.yh);
      ctx.globalAlpha = P.dark ? 0.1 : 0.07;
      ctx.fillStyle = P.wing;
      poly(ctx, WING_L, ox, oy, u, false);
      ctx.fill();
      poly(ctx, WING_L, ox, oy, u, true);
      ctx.fill();
      ctx.restore();
      ctx.globalAlpha = 1;

      // Long shadows, then the players, far to near.
      var order = figs.slice().sort(function (a, b) {
        return b.z - a.z;
      });
      var hover = null;
      var best = 46;
      order.forEach(function (f) {
        var p = proj(f.x, f.z);
        var fh = 92 * p.s * clamp(g.w / 1200, 0.6, 1.2);
        var alpha = clamp(f.fade, 0, 1);
        if (alpha <= 0) return;
        var dx = p.x - vpx;
        var dy = p.y - (g.yh - 30);
        var dl = Math.sqrt(dx * dx + dy * dy) || 1;
        var sl = fh * 2.6;
        ctx.globalAlpha = alpha * (P.dark ? 0.55 : 0.32);
        ctx.fillStyle = P.shadow;
        ctx.beginPath();
        ctx.moveTo(p.x - fh * 0.12, p.y);
        ctx.lineTo(p.x + fh * 0.12, p.y);
        ctx.lineTo(p.x + (dx / dl) * sl + fh * 0.05, p.y + (dy / dl) * sl);
        ctx.lineTo(p.x + (dx / dl) * sl - fh * 0.05, p.y + (dy / dl) * sl);
        ctx.closePath();
        ctx.fill();
        var pr = sigmoid(f.L);
        var bob = Math.abs(Math.sin(f.ph)) * fh * 0.025;
        ctx.globalAlpha = alpha;
        if (f.guilty && !f.gone) {
          // The ring of doubt under the feet: an arc that closes as trust drains.
          ctx.strokeStyle = P.guilty;
          ctx.lineWidth = Math.max(1, fh * 0.03);
          ctx.beginPath();
          ctx.ellipse(p.x, p.y, fh * 0.42, fh * 0.12, 0, -Math.PI / 2, -Math.PI / 2 + Math.PI * 2 * pr);
          ctx.stroke();
        }
        ctx.fillStyle = f.guilty && pr > 0.4 ? P.guilty : P.fig;
        ctx.beginPath();
        ctx.moveTo(p.x - fh * 0.13, p.y - bob);
        ctx.quadraticCurveTo(p.x - fh * 0.15, p.y - fh * 0.62 - bob, p.x, p.y - fh * 0.78 - bob);
        ctx.quadraticCurveTo(p.x + fh * 0.15, p.y - fh * 0.62 - bob, p.x + fh * 0.13, p.y - bob);
        ctx.closePath();
        ctx.fill();
        ctx.beginPath();
        ctx.arc(p.x, p.y - fh * 0.9 - bob, fh * 0.1, 0, Math.PI * 2);
        ctx.fill();
        f._sx = p.x;
        f._sy = p.y - fh * 0.5;
        f._fh = fh;
        if (pointer.has) {
          var md = Math.hypot(pointer.sx - p.x, pointer.sy - f._sy);
          if (md < best) {
            best = md;
            hover = f;
          }
        }
      });
      ctx.globalAlpha = 1;

      // The witness: blades, the eye and the blade that is its pupil.
      var open = scroll;
      wingBlades(ctx, ox, oy, u, false, t, open, P.wing, 1);
      wingBlades(ctx, ox, oy, u, true, t, open, P.wing, 1);
      var look = pointer.has ? clamp((pointer.sx - ex) / (w * 0.35), -1, 1) : Math.sin(t * 0.4) * 0.5;
      var lookY = pointer.has ? clamp((pointer.sy - ey) / (h * 0.6), -1, 1) : 0;
      var blink = 1;
      var bt = t % 7.3;
      if (!reduced && bt < 0.18) blink = Math.abs(Math.cos((bt / 0.18) * Math.PI));
      ctx.save();
      ctx.beginPath();
      ctx.rect(ox + 26 * u, oy + 2 * u, 12 * u, 46 * u);
      ctx.clip();
      ctx.translate(ex + look * 1.1 * u, ey + lookY * 1.2 * u);
      ctx.scale(1, blink);
      ctx.strokeStyle = P.iris;
      for (var q = 0; q < 12; q++) {
        ctx.globalAlpha = 0.22 + q * 0.06;
        ctx.lineWidth = q === 11 ? 1.8 : 0.9;
        ctx.beginPath();
        ctx.arc(0, 0, (2 + q * 0.62) * u, 0, Math.PI * 2);
        ctx.stroke();
      }
      ctx.restore();
      ctx.globalAlpha = 1;
      ctx.save();
      ctx.translate(look * 2 * u, lookY * 1.4 * u);
      ctx.translate(ex, ey);
      ctx.scale(1, blink * 0.3 + 0.7);
      ctx.translate(-ex, -ey);
      poly(ctx, BLADE, ox, oy, u, false);
      ctx.fillStyle = P.blade;
      ctx.fill();
      ctx.restore();
      var tipX = ex + look * 2 * u;
      var tipY = oy + 40.5 * u;

      // Verdicts: a beam from the tip of the blade to the guilty one.
      beams.forEach(function (b) {
        var k = b.life / b.max;
        var a = k < 0.15 ? k / 0.15 : 1 - (k - 0.15) / 0.85;
        ctx.save();
        if (P.dark) ctx.globalCompositeOperation = 'lighter';
        ctx.globalAlpha = a * 0.9;
        var wd = 3 + 10 * (1 - k);
        var gr = ctx.createLinearGradient(tipX, tipY, b.x, b.y);
        gr.addColorStop(0, P.blade);
        gr.addColorStop(1, P.beam);
        ctx.fillStyle = gr;
        ctx.beginPath();
        ctx.moveTo(tipX - 1, tipY);
        ctx.lineTo(tipX + 1, tipY);
        ctx.lineTo(b.x + wd, b.y);
        ctx.lineTo(b.x - wd, b.y);
        ctx.closePath();
        ctx.fill();
        ctx.strokeStyle = P.beam;
        ctx.lineWidth = 1.5;
        ctx.globalAlpha = a;
        ctx.beginPath();
        ctx.ellipse(b.x, b.y, 10 + k * 120, 3 + k * 32, 0, 0, Math.PI * 2);
        ctx.stroke();
        ctx.restore();
        if (S.actions && k < 0.85) {
          ctx.globalAlpha = a;
          ctx.fillStyle = P.beam;
          ctx.font = '600 12px ' + P.mono;
          ctx.textAlign = 'center';
          ctx.fillText(String(S.actions.Kick || '').toUpperCase(), b.x, b.y - 70 - k * 30);
          ctx.globalAlpha = 1;
        }
      });
      dust.forEach(function (d) {
        ctx.globalAlpha = 1 - d.life / d.max;
        ctx.fillStyle = P.beam;
        ctx.fillRect(d.x, d.y, 2, 2);
      });
      ctx.globalAlpha = 1;

      // Signals rising from the players.
      ctx.font = '500 11px ' + P.mono;
      ctx.textAlign = 'center';
      tags.forEach(function (x) {
        if (x.f._sx == null) return;
        var k = x.life / x.max;
        ctx.globalAlpha = (1 - k) * (x.hot ? 1 : 0.55);
        ctx.fillStyle = x.hot ? P.guilty : P.text;
        ctx.fillText(x.text, x.f._sx, x.f._sy - x.f._fh * 0.7 - 18 - k * 34);
      });
      ctx.globalAlpha = 1;

      // The player under the pointer shows its standing.
      if (hover && S.player && !hover.gone) {
        var label = fmt(S.player, { id: hover.id }) + '   ' + (S.trust || '') + ' ' + (100 * (1 - sigmoid(hover.L))).toFixed(1);
        ctx.font = '500 12px ' + P.mono;
        var tw = ctx.measureText(label).width;
        var lx = clamp(hover._sx, tw / 2 + 8, w - tw / 2 - 8);
        var ly = hover._sy - hover._fh * 0.6 - 14;
        ctx.globalAlpha = 0.9;
        ctx.fillStyle = P.sky0;
        ctx.fillRect(lx - tw / 2 - 8, ly - 14, tw + 16, 20);
        ctx.globalAlpha = 1;
        ctx.fillStyle = P.text;
        ctx.textAlign = 'center';
        ctx.fillText(label, lx, ly);
      }
    }

    layout();
    if (reduced) {
      // One still frame: a trial at the moment the verdict falls.
      for (var s0 = 0; s0 < 60 * 16 && !beams.length; s0++) {
        if (s0 === 30) trialStart();
        step(1 / 60);
      }
      for (var s1 = 0; s1 < 10; s1++) step(1 / 60);
      draw();
    } else {
      var lp = loop(sec, function (dt) {
        step(dt);
        draw();
      });
      window.addEventListener(
        'pointermove',
        function (e) {
          var r = cv.getBoundingClientRect();
          pointer.sx = e.clientX - r.left;
          pointer.sy = e.clientY - r.top;
          pointer.has = pointer.sy > -40 && pointer.sy < r.height + 40;
          pointer.x = clamp(pointer.sx / r.width, 0, 1);
          pointer.y = clamp(pointer.sy / r.height, 0, 1);
        },
        { passive: true },
      );
      window.addEventListener(
        'scroll',
        function () {
          var r = sec.getBoundingClientRect();
          scroll = clamp(-r.top / Math.max(1, r.height), 0, 1);
          sec.style.setProperty('--hh-s', scroll.toFixed(3));
          lp.kick();
        },
        { passive: true },
      );
    }
    var redraw = function () {
      layout();
      if (reduced) draw();
    };
    window.addEventListener('resize', redraw);
    onTheme(function () {
      P = palette(sec);
      if (reduced) draw();
    });
    if (doc.fonts && doc.fonts.ready) doc.fonts.ready.then(redraw);
  }

  // ------------------------------------------------------------ trial

  var THRESH = [
    ['Kick', 0.97],
    ['ShadowQueue', 0.85],
    ['Review', 0.6],
  ];
  var PRIOR = -4.2;
  var CHEATS = {
    aimbot: { speed: 1, events: [['aim.snap', 2.1, 1.2], ['aim.model', 5.5, 0.9]] },
    speed: { speed: 2.4, events: [['movement.speed', 1.5, 0.75], ['network.timescale', 4.5, 1.1]] },
    wall: { speed: 1, events: [['info.decoy', 2.4, 1.5]] },
    teleport: { speed: 1, events: [['movement.teleport', 2.8, 1.45]] },
  };
  var KINDS = ['aimbot', 'speed', 'wall', 'teleport'];

  function trial(box) {
    var cv = box.querySelector('.tr-arena');
    var ledger = box.querySelector('.tr-ledger');
    var feed = box.querySelector('.tr-feed');
    var live = box.querySelector('[data-tr-live]');
    var clock = box.querySelector('.tr-clock');
    var toggle = box.querySelector('.tr-toggle');
    var toggleL = box.querySelector('.tr-toggle-l');
    var S = readJson(box.querySelector('.tr-strings'));
    var P = palette(box);
    var size = null;
    var st;
    var running = !reduced;

    function reset(seed) {
      var rand = rng(seed);
      st = { rand: rand, t: 0, players: [], nextId: 1, idle: 3, rows: [], feed: [], dirty: true, fx: [], sweep: 0 };
      for (var i = 0; i < 8; i++) st.players.push(newPlayer());
      ledger.innerHTML = '';
      st.players.forEach(function (p, i) {
        st.rows[i] = row();
        ledger.appendChild(st.rows[i].li);
      });
      feed.innerHTML = '';
      var quiet = doc.createElement('li');
      quiet.className = 'tr-quiet';
      quiet.textContent = box.getAttribute('data-quiet') || '';
      if (quiet.textContent) feed.appendChild(quiet);
    }
    box.setAttribute('data-quiet', (feed.querySelector('.tr-quiet') || {}).textContent || '');

    function newPlayer() {
      var r = st.rand;
      var a = r() * Math.PI * 2;
      var d = 0.3 + r() * 0.55;
      return { id: st.nextId++, x: Math.cos(a) * d, y: Math.sin(a) * d, h: r() * 6.28, tx: 0, ty: 0, kind: null, L: PRIOR, action: 'None', due: {}, gone: 0, flash: 0, decoy: 0, trail: [], aim: null };
    }
    function retarget(p) {
      var a = st.rand() * Math.PI * 2;
      var d = 0.2 + st.rand() * 0.66;
      p.tx = Math.cos(a) * d;
      p.ty = Math.sin(a) * d;
    }

    function row() {
      var li = doc.createElement('li');
      li.className = 'tr-row';
      li.innerHTML = '<span class="tr-who"><b></b><small></small></span><span class="tr-bar"><i></i><u style="--p:40"></u><u style="--p:15"></u><u style="--p:3"></u></span><span class="tr-num"></span><span class="tr-act"></span>';
      return { li: li, b: li.querySelector('b'), small: li.querySelector('small'), bar: li.querySelector('i'), num: li.querySelector('.tr-num'), act: li.querySelector('.tr-act') };
    }

    function actionOf(p) {
      var pr = sigmoid(p.L);
      for (var i = 0; i < THRESH.length; i++) if (pr >= THRESH[i][1]) return THRESH[i][0];
      return 'Log';
    }
    function rank(a) {
      return ['None', 'Log', 'Review', 'ShadowQueue', 'Kick'].indexOf(a);
    }

    function summary(rule, r) {
      var s = S.sum || {};
      if (rule === 'aim.snap') return fmt(s[rule], { a: 3 + Math.floor(r() * 3), b: (38 + r() * 34).toFixed(0) });
      if (rule === 'aim.model') return fmt(s[rule], { a: (0.972 + r() * 0.024).toFixed(3), b: '0.97' });
      if (rule === 'movement.speed') return fmt(s[rule], { a: (9.2 + r() * 3).toFixed(1), b: '7.0' });
      if (rule === 'network.timescale') return fmt(s[rule], { a: (18 + r() * 12).toFixed(1) });
      if (rule === 'info.decoy') return fmt(s[rule], { a: 2 + Math.floor(r() * 3) });
      if (rule === 'movement.teleport') return fmt(S.teleport, { a: (18 + r() * 22).toFixed(1), b: '33' });
      return rule;
    }

    function signal(p, rule, llr, text) {
      p.L += llr;
      var before = p.action;
      var act = actionOf(p);
      if (rank(act) > rank(before)) p.action = act;
      p.flash = 1;
      st.fx.push({ kind: 'ring', x: p.x, y: p.y, life: 0, max: 0.9, hot: !!p.kind });
      var item = { t: st.t, id: p.id, rule: rule, text: text, llr: llr, action: act };
      st.feed.unshift(item);
      if (st.feed.length > 6) st.feed.length = 6;
      st.dirty = true;
      st.feedDirty = true;
      if (rank(act) >= 2 && rank(act) > rank(before) && live) live.textContent = fmt(S.announce, { player: fmt(S.player, { id: p.id }), action: S.actions[act] });
      if (act === 'Kick') {
        p.gone = 0.001;
        st.fx.push({ kind: 'beam', x: p.x, y: p.y, life: 0, max: 1.4 });
      }
    }

    function send(kind) {
      var pool = st.players.filter(function (p) {
        return !p.kind && !p.gone;
      });
      if (!pool.length) return;
      var p = pool[Math.floor(st.rand() * pool.length)];
      p.kind = kind;
      p.due = {};
      CHEATS[kind].events.forEach(function (e, i) {
        p.due[e[0]] = 0.6 + i * 1.3;
      });
      st.idle = 9;
      st.dirty = true;
    }

    function step(dt) {
      st.t += dt;
      st.sweep += dt * 0.5;
      var anyCheat = st.players.some(function (p) {
        return p.kind && !p.gone;
      });
      if (!anyCheat) {
        st.idle -= dt;
        if (st.idle <= 0) send(KINDS[Math.floor(st.rand() * KINDS.length)]);
      }
      st.players.forEach(function (p, i) {
        if (p.gone) {
          p.gone += dt;
          if (p.gone > 3.2) {
            st.players[i] = newPlayer();
            st.dirty = true;
          }
          return;
        }
        var c = p.kind ? CHEATS[p.kind] : null;
        var dx = p.tx - p.x;
        var dy = p.ty - p.y;
        var d = Math.hypot(dx, dy);
        var v = 0.09 * (c ? c.speed : 1);
        if (d < 0.03) retarget(p);
        else {
          p.x += (dx / d) * v * dt;
          p.y += (dy / d) * v * dt;
          var want = Math.atan2(dy, dx);
          var dh = Math.atan2(Math.sin(want - p.h), Math.cos(want - p.h));
          p.h += dh * Math.min(1, dt * (p.kind === 'aimbot' ? 30 : 3));
        }
        if (p.kind === 'speed') {
          p.trail.push([p.x, p.y]);
          if (p.trail.length > 18) p.trail.shift();
        } else p.trail.length = 0;
        if (p.kind === 'wall') p.decoy = Math.min(1, p.decoy + dt);
        p.flash = Math.max(0, p.flash - dt * 1.5);
        // Evidence fades towards the prior (half life about 28 s).
        p.L = PRIOR + (p.L - PRIOR) * Math.exp(-dt / 40);
        if (c) {
          c.events.forEach(function (e) {
            p.due[e[0]] -= dt;
            if (p.due[e[0]] <= 0) {
              p.due[e[0]] = e[1] * (0.8 + st.rand() * 0.4);
              if (e[0] === 'movement.teleport') {
                var ox = p.x;
                var oy = p.y;
                var a = st.rand() * Math.PI * 2;
                p.x = Math.cos(a) * 0.6;
                p.y = Math.sin(a) * 0.6;
                st.fx.push({ kind: 'jump', x: ox, y: oy, x2: p.x, y2: p.y, life: 0, max: 1.2 });
                retarget(p);
              }
              if (e[0] === 'aim.snap') {
                var other = st.players[(i + 1 + Math.floor(st.rand() * 7)) % st.players.length];
                p.h = Math.atan2(other.y - p.y, other.x - p.x);
                st.fx.push({ kind: 'snap', x: p.x, y: p.y, x2: other.x, y2: other.y, life: 0, max: 0.5 });
              }
              signal(p, e[0], e[2] * (0.85 + st.rand() * 0.3), summary(e[0], st.rand));
            }
          });
        } else if (st.rand() < dt * 0.012) {
          // Honest players lag too. One weak flag, logged, and it fades.
          signal(p, 'movement.speed', 0.35, fmt((S.sum || {})['movement.speed'], { a: (7.3 + st.rand() * 0.8).toFixed(1), b: '7.0' }));
        }
      });
      st.fx = st.fx.filter(function (f) {
        f.life += dt;
        return f.life < f.max;
      });
      st.lastUi = (st.lastUi || 0) + dt;
    }

    // DOM: the ledger and the feed, refreshed a few times a second.
    function ui() {
      st.players.forEach(function (p, i) {
        var r = st.rows[i];
        var pr = sigmoid(p.L);
        var trust = 100 * (1 - pr);
        r.b.textContent = fmt(S.player, { id: p.id });
        r.small.textContent = p.kind ? S.truth : '';
        r.bar.style.width = trust.toFixed(1) + '%';
        r.num.textContent = trust.toFixed(1);
        var a = p.action === 'None' ? '' : S.actions[p.action];
        if (r.act.textContent !== a) r.act.textContent = a;
        r.li.className = 'tr-row act-' + p.action.toLowerCase() + (p.kind ? ' is-cheat' : '') + (p.gone ? ' is-gone' : '');
      });
      if (st.feedDirty) {
        st.feedDirty = false;
        feed.innerHTML = '';
        st.feed.forEach(function (it) {
          var li = doc.createElement('li');
          li.className = 'tr-ev act-' + it.action.toLowerCase();
          var m = Math.floor(it.t / 60);
          var s = (it.t % 60).toFixed(1);
          li.innerHTML = '<span class="tr-ev-h"><time></time><b></b><code></code><em></em></span><span class="tr-ev-s"></span>';
          li.querySelector('time').textContent = (m < 10 ? '0' : '') + m + ':' + (s.length < 4 ? '0' : '') + s;
          li.querySelector('b').textContent = fmt(S.player, { id: it.id });
          li.querySelector('code').textContent = it.rule;
          li.querySelector('em').textContent = S.actions[it.action];
          li.querySelector('.tr-ev-s').textContent = it.text + '  (' + S.weight + ' +' + it.llr.toFixed(2) + ')';
          feed.appendChild(li);
        });
      }
      var mm = Math.floor(st.t / 60);
      var ss = Math.floor(st.t % 60);
      clock.textContent = (mm < 10 ? '0' : '') + mm + ':' + (ss < 10 ? '0' : '') + ss;
    }

    function draw() {
      size = fitCanvas(cv);
      var ctx = size.ctx;
      var w = size.w;
      var h = size.h;
      var cx = w / 2;
      var cy = h / 2;
      var R = Math.min(w, h) * 0.45;
      var X = function (x) {
        return cx + x * R;
      };
      var Y = function (y) {
        return cy + y * R;
      };
      ctx.clearRect(0, 0, w, h);
      // The floor of the hall: rings, rays and the attention of the server sweeping round.
      ctx.strokeStyle = P.line;
      ctx.lineWidth = 1;
      for (var k = 1; k <= 6; k++) {
        ctx.globalAlpha = k === 6 ? 1 : 0.7;
        ctx.beginPath();
        ctx.arc(cx, cy, (R * k) / 6, 0, Math.PI * 2);
        ctx.stroke();
      }
      for (var a = 0; a < 24; a++) {
        var an = (a / 24) * Math.PI * 2;
        ctx.globalAlpha = a % 6 ? 0.45 : 0.9;
        ctx.beginPath();
        ctx.moveTo(cx + Math.cos(an) * R * 0.17, cy + Math.sin(an) * R * 0.17);
        ctx.lineTo(cx + Math.cos(an) * R, cy + Math.sin(an) * R);
        ctx.stroke();
      }
      ctx.globalAlpha = 1;
      var sw = st.sweep % (Math.PI * 2);
      var sg = ctx.createConicGradient ? ctx.createConicGradient(sw - 0.6, cx, cy) : null;
      if (sg) {
        sg.addColorStop(0, 'rgba(0,0,0,0)');
        sg.addColorStop(0.095, P.sun);
        sg.addColorStop(0.1, 'rgba(0,0,0,0)');
        ctx.fillStyle = sg;
        ctx.globalAlpha = 0.5;
        ctx.beginPath();
        ctx.arc(cx, cy, R, 0, Math.PI * 2);
        ctx.fill();
        ctx.globalAlpha = 1;
      }
      // Cover: four short walls.
      ctx.strokeStyle = P.fig;
      ctx.globalAlpha = 0.5;
      ctx.lineWidth = 3;
      [[-0.5, -0.15, -0.5, 0.2], [0.45, -0.3, 0.45, 0.05], [-0.15, 0.5, 0.25, 0.5], [-0.2, -0.55, 0.15, -0.55]].forEach(function (s) {
        ctx.beginPath();
        ctx.moveTo(X(s[0]), Y(s[1]));
        ctx.lineTo(X(s[2]), Y(s[3]));
        ctx.stroke();
      });
      ctx.globalAlpha = 1;
      // The witness at the centre.
      var u = (R * 0.22) / 64;
      poly(ctx, WING_L, cx - 32 * u, cy - 32 * u, u, false);
      ctx.fillStyle = P.wing;
      ctx.fill();
      poly(ctx, WING_L, cx - 32 * u, cy - 32 * u, u, true);
      ctx.fill();
      poly(ctx, BLADE, cx - 32 * u, cy - 32 * u, u, false);
      ctx.fillStyle = P.blade;
      ctx.fill();

      // Effects under the players.
      st.fx.forEach(function (f) {
        var k = f.life / f.max;
        if (f.kind === 'ring') {
          ctx.globalAlpha = 1 - k;
          ctx.strokeStyle = f.hot ? P.guilty : P.text;
          ctx.lineWidth = 1.2;
          ctx.beginPath();
          ctx.arc(X(f.x), Y(f.y), 8 + k * 26, 0, Math.PI * 2);
          ctx.stroke();
        } else if (f.kind === 'jump') {
          ctx.globalAlpha = 1 - k;
          ctx.strokeStyle = P.guilty;
          ctx.setLineDash([3, 4]);
          ctx.lineWidth = 1.2;
          ctx.beginPath();
          ctx.moveTo(X(f.x), Y(f.y));
          ctx.lineTo(X(f.x2), Y(f.y2));
          ctx.stroke();
          ctx.setLineDash([]);
        } else if (f.kind === 'snap') {
          ctx.globalAlpha = 1 - k;
          ctx.strokeStyle = P.guilty;
          ctx.lineWidth = 1;
          ctx.beginPath();
          ctx.moveTo(X(f.x), Y(f.y));
          ctx.lineTo(X(f.x2), Y(f.y2));
          ctx.stroke();
        } else if (f.kind === 'beam') {
          var a2 = k < 0.2 ? k / 0.2 : 1 - (k - 0.2) / 0.8;
          ctx.save();
          if (P.dark) ctx.globalCompositeOperation = 'lighter';
          ctx.globalAlpha = a2;
          ctx.strokeStyle = P.beam;
          ctx.lineWidth = 3 * (1 - k) + 1;
          ctx.beginPath();
          ctx.moveTo(cx, cy + 8 * u);
          ctx.lineTo(X(f.x), Y(f.y));
          ctx.stroke();
          ctx.beginPath();
          ctx.arc(X(f.x), Y(f.y), 30 * (1 - k) + 6, 0, Math.PI * 2);
          ctx.stroke();
          ctx.restore();
        }
      });
      ctx.globalAlpha = 1;

      ctx.font = '600 11px ' + P.mono;
      ctx.textAlign = 'center';
      st.players.forEach(function (p) {
        var px = X(p.x);
        var py = Y(p.y);
        var fade = p.gone ? Math.max(0, 1 - p.gone / 1.2) : 1;
        if (fade <= 0) return;
        var pr = sigmoid(p.L);
        ctx.globalAlpha = fade;
        if (p.trail.length) {
          ctx.fillStyle = P.guilty;
          p.trail.forEach(function (q, j) {
            ctx.globalAlpha = (fade * j) / p.trail.length / 2;
            ctx.fillRect(X(q[0]) - 1.5, Y(q[1]) - 1.5, 3, 3);
          });
          ctx.globalAlpha = fade;
        }
        if (p.kind === 'wall' && p.decoy > 0) {
          // The decoy: sent only to this client, behind a wall. Only a wallhack draws it.
          var dxp = X(-p.x * 0.6);
          var dyp = Y(-p.y * 0.6 + 0.08);
          ctx.setLineDash([2, 3]);
          ctx.strokeStyle = P.text;
          ctx.globalAlpha = fade * 0.7 * p.decoy;
          ctx.beginPath();
          ctx.arc(dxp, dyp, 6, 0, Math.PI * 2);
          ctx.stroke();
          ctx.setLineDash([]);
          p.h = Math.atan2(dyp - py, dxp - px);
          ctx.globalAlpha = fade;
        }
        // View cone.
        var col = p.kind && pr > 0.3 ? P.guilty : P.fig;
        ctx.fillStyle = col;
        ctx.globalAlpha = fade * 0.18;
        ctx.beginPath();
        ctx.moveTo(px, py);
        ctx.arc(px, py, 34, p.h - 0.38, p.h + 0.38);
        ctx.closePath();
        ctx.fill();
        ctx.globalAlpha = fade;
        // Trust ring: the arc that is left is the trust.
        ctx.strokeStyle = col;
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.arc(px, py, 10, -Math.PI / 2, -Math.PI / 2 + Math.PI * 2 * (1 - pr));
        ctx.stroke();
        ctx.beginPath();
        ctx.arc(px, py, 5 + p.flash * 2, 0, Math.PI * 2);
        ctx.fill();
        ctx.fillStyle = P.text;
        ctx.fillText(String(p.id), px, py - 16);
      });
      ctx.globalAlpha = 1;
    }

    function frame(dt) {
      if (running) step(dt);
      draw();
      if (st.dirty || st.lastUi > 0.25) {
        st.dirty = false;
        st.lastUi = 0;
        ui();
      }
    }

    function setRunning(on) {
      running = on;
      toggle.setAttribute('aria-pressed', String(!on));
      if (toggleL) toggleL.textContent = on ? S.pause : S.play;
      toggle.classList.toggle('is-paused', !on);
      if (on) lp && lp.kick();
    }

    reset(11);
    var lp = null;
    if (reduced) {
      // A still: run 40 simulated seconds so a verdict has already fallen.
      for (var i = 0; i < 40 * 30; i++) step(1 / 30);
      st.fx = [];
      ui();
      draw();
    }
    lp = loop(box, function (dt) {
      if (!running && reduced) return;
      frame(dt);
    });
    setRunning(!reduced);

    toggle.addEventListener('click', function () {
      setRunning(!running);
    });
    box.querySelector('.tr-reset').addEventListener('click', function () {
      reset(11 + Math.floor(Math.random() * 1000));
      ui();
      draw();
    });
    Array.prototype.forEach.call(box.querySelectorAll('.tr-cheat'), function (b) {
      b.addEventListener('click', function () {
        send(b.getAttribute('data-cheat'));
        if (!running) setRunning(true);
        ui();
      });
    });
    window.addEventListener('resize', function () {
      draw();
    });
    onTheme(function () {
      P = palette(box);
      draw();
    });
  }

  function init() {
    var h = doc.querySelector('[data-hall-hero]');
    if (h) hero(h);
    var tr = doc.querySelector('[data-trial]');
    if (tr) trial(tr);
  }
  if (doc.readyState === 'loading') doc.addEventListener('DOMContentLoaded', init);
  else init();
})();
