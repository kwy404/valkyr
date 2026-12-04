/* SVG charts drawn from data, with no chart library. Each generator returns
   an SVG string sized to the container. The v-chart directive renders it and,
   on updates, morphs the existing nodes in place so paths animate (CSS
   transitions on `d`) instead of being redrawn. Hover targets carry a
   data-tip attribute that the directive turns into a tooltip. */
(function () {
  'use strict';
  var VK = window.VK;
  var esc = VK.esc;
  var C = (VK.charts = {});
  var uid = 0;

  var COLORS = { gold: 'var(--vk-gold)', cyan: 'var(--vk-cyan)', red: 'var(--vk-red)', green: 'var(--vk-green)', violet: 'var(--vk-violet)', orange: 'var(--vk-orange)', blue: 'var(--vk-blue)', ink: 'var(--vk-ink3)', steel: 'var(--vk-ink3)' };
  var col = function (c) { return COLORS[c] || c || COLORS.gold; };
  var f1 = function (x) { return Math.round(x * 10) / 10; };

  function nice(max) {
    if (max <= 0) return 1;
    var e = Math.pow(10, Math.floor(Math.log10(max)));
    var m = max / e;
    var n = m <= 1 ? 1 : m <= 2 ? 2 : m <= 2.5 ? 2.5 : m <= 5 ? 5 : 10;
    return n * e;
  }

  // Smooth path through points (Catmull-Rom converted to cubic Bezier).
  function smooth(pts) {
    if (!pts.length) return '';
    var d = 'M' + f1(pts[0][0]) + ' ' + f1(pts[0][1]);
    for (var i = 0; i < pts.length - 1; i++) {
      var p0 = pts[i - 1] || pts[i];
      var p1 = pts[i];
      var p2 = pts[i + 1];
      var p3 = pts[i + 2] || p2;
      var c1x = p1[0] + (p2[0] - p0[0]) / 6;
      var c1y = p1[1] + (p2[1] - p0[1]) / 6;
      var c2x = p2[0] - (p3[0] - p1[0]) / 6;
      var c2y = p2[1] - (p3[1] - p1[1]) / 6;
      d += 'C' + f1(c1x) + ' ' + f1(c1y) + ' ' + f1(c2x) + ' ' + f1(c2y) + ' ' + f1(p2[0]) + ' ' + f1(p2[1]);
    }
    return d;
  }
  function straight(pts) {
    return pts.map(function (p, i) { return (i ? 'L' : 'M') + f1(p[0]) + ' ' + f1(p[1]); }).join('');
  }

  function grad(id, color, top, bottom) {
    return '<linearGradient id="' + id + '" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="' + color + '" stop-opacity="' + top + '"/><stop offset="1" stop-color="' + color + '" stop-opacity="' + bottom + '"/></linearGradient>';
  }

  function xfmt(kind, t) {
    if (kind === 'day') return new Intl.DateTimeFormat(VK.locale(), { month: 'short', day: 'numeric' }).format(new Date(t));
    if (kind === 'idx') return String(t);
    return VK.hhmm(t);
  }

  // Line or area chart over time. spec: { series: [{ name, color, values: [{t, v}], area }], h, yfmt, xfmt, yMax, ticksX }
  C.area = function (spec, w) {
    var h = spec.h || 220;
    var padL = spec.padL === undefined ? 44 : spec.padL;
    var padR = 10;
    var padT = 12;
    var padB = 24;
    var iw = Math.max(10, w - padL - padR);
    var ih = h - padT - padB;
    var series = spec.series || [];
    var all = [];
    series.forEach(function (s) { all = all.concat(s.values); });
    if (!all.length) return '<svg class="vk-chart" width="' + w + '" height="' + h + '"></svg>';
    var t0 = Math.min.apply(null, all.map(function (p) { return p.t; }));
    var t1 = Math.max.apply(null, all.map(function (p) { return p.t; }));
    var yMax = spec.yMax || nice(Math.max.apply(null, all.map(function (p) { return p.v; })) * 1.12);
    var yMin = spec.yMin || 0;
    var X = function (t) { return padL + ((t - t0) / Math.max(1, t1 - t0)) * iw; };
    var Y = function (v) { return padT + ih - ((v - yMin) / (yMax - yMin)) * ih; };
    var id = spec.id || 'c' + uid++;
    var yf = spec.yfmt || function (v) { return VK.compact(v); };
    var out = ['<svg class="vk-chart" width="' + w + '" height="' + h + '" viewBox="0 0 ' + w + ' ' + h + '" role="img" aria-label="' + esc(spec.label || '') + '"><defs>'];
    series.forEach(function (s, i) { out.push(grad(id + 'g' + i, col(s.color), s.area === false ? 0 : 0.32, 0)); });
    out.push('</defs><g class="grid">');
    for (var k = 0; k <= 4; k++) {
      var v = yMin + ((yMax - yMin) * k) / 4;
      var y = Y(v);
      out.push('<line x1="' + padL + '" x2="' + (w - padR) + '" y1="' + f1(y) + '" y2="' + f1(y) + '"' + (k === 0 ? ' class="base"' : '') + '/>');
      out.push('<text x="' + (padL - 8) + '" y="' + f1(y + 3) + '" text-anchor="end">' + esc(yf(v)) + '</text>');
    }
    var nx = spec.ticksX || (w < 420 ? 3 : 6);
    for (var j = 0; j <= nx; j++) {
      var tt = t0 + ((t1 - t0) * j) / nx;
      out.push('<text x="' + f1(X(tt)) + '" y="' + (h - 6) + '" text-anchor="' + (j === 0 ? 'start' : j === nx ? 'end' : 'middle') + '">' + esc(xfmt(spec.xfmt, tt)) + '</text>');
    }
    out.push('</g>');
    if (spec.band) {
      out.push('<rect x="' + padL + '" width="' + iw + '" y="' + f1(Y(spec.band[1])) + '" height="' + f1(Y(spec.band[0]) - Y(spec.band[1])) + '" fill="' + col(spec.bandColor || 'green') + '" opacity=".07"/>');
    }
    if (spec.marks) {
      spec.marks.forEach(function (mk) {
        out.push('<line x1="' + f1(X(mk.t)) + '" x2="' + f1(X(mk.t)) + '" y1="' + padT + '" y2="' + (padT + ih) + '" stroke="' + col(mk.color || 'red') + '" stroke-dasharray="3 3" opacity=".7"/>');
        out.push('<text x="' + f1(X(mk.t) + 4) + '" y="' + (padT + 10) + '" style="fill:' + col(mk.color || 'red') + '">' + esc(mk.label) + '</text>');
      });
    }
    series.forEach(function (s, i) {
      var pts = s.values.map(function (p) { return [X(p.t), Y(p.v)]; });
      var line = (spec.step ? straight : smooth)(pts);
      if (s.area !== false) out.push('<path class="area fadein" d="' + line + 'L' + f1(pts[pts.length - 1][0]) + ' ' + (padT + ih) + 'L' + f1(pts[0][0]) + ' ' + (padT + ih) + 'Z" fill="url(#' + id + 'g' + i + ')"/>');
      out.push('<path class="line draw" d="' + line + '" stroke="' + col(s.color) + '"' + (s.dash ? ' stroke-dasharray="5 4" style="animation:none;stroke-dashoffset:0"' : '') + (s.glow ? ' style="filter:drop-shadow(0 0 6px ' + col(s.color) + ')"' : '') + '/>');
      if (s.dots) pts.forEach(function (p, pi) { out.push('<circle cx="' + f1(p[0]) + '" cy="' + f1(p[1]) + '" r="3" fill="var(--vk-panel)" stroke="' + col(s.dotColor ? s.dotColor(s.values[pi].v) : s.color) + '" stroke-width="2"/>'); });
      var lp = pts[pts.length - 1];
      if (s.endDot !== false) out.push('<circle cx="' + f1(lp[0]) + '" cy="' + f1(lp[1]) + '" r="4" fill="' + col(s.color) + '" stroke="var(--vk-panel)" stroke-width="2"/>');
    });
    // Hover columns
    var first = series[0].values;
    var colW = iw / Math.max(1, first.length - 1);
    first.forEach(function (p, i) {
      var tip = '<b>' + series.map(function (s) { var sv = s.values[i]; return esc(sv ? (s.fmt || yf)(sv.v) : '-'); }).join(' / ') + '</b> ' + esc(xfmt(spec.xfmt, p.t));
      out.push('<rect x="' + f1(X(p.t) - colW / 2) + '" y="' + padT + '" width="' + f1(Math.max(colW, 1)) + '" height="' + ih + '" fill="transparent" data-tip="' + esc(tip) + '"/>');
    });
    out.push('</svg>');
    return out.join('');
  };

  // Vertical bars. spec: { values: [{ label, v, color, tip }], h, yfmt, gap }
  C.bars = function (spec, w) {
    var h = spec.h || 180;
    var padL = 36;
    var padB = spec.noLabels ? 6 : 22;
    var padT = 10;
    var ih = h - padT - padB;
    var iw = w - padL - 6;
    var vals = spec.values || [];
    var max = spec.yMax || nice(Math.max.apply(null, vals.map(function (x) { return x.v; }).concat([1])) * 1.1);
    var bw = iw / Math.max(1, vals.length);
    var gap = Math.min(spec.gap === undefined ? 4 : spec.gap, bw * 0.3);
    var id = 'b' + uid++;
    var out = ['<svg class="vk-chart" width="' + w + '" height="' + h + '" viewBox="0 0 ' + w + ' ' + h + '" role="img" aria-label="' + esc(spec.label || '') + '"><defs>'];
    var colors = {};
    vals.forEach(function (x) { colors[x.color || 'gold'] = 1; });
    Object.keys(colors).forEach(function (c) { out.push(grad(id + c, col(c), 0.95, 0.35)); });
    out.push('</defs><g class="grid">');
    for (var k = 0; k <= 3; k++) {
      var y = padT + ih - (ih * k) / 3;
      out.push('<line x1="' + padL + '" x2="' + w + '" y1="' + f1(y) + '" y2="' + f1(y) + '"' + (k === 0 ? ' class="base"' : '') + '/><text x="' + (padL - 6) + '" y="' + f1(y + 3) + '" text-anchor="end">' + esc((spec.yfmt || VK.compact)(spec.sqrt ? max * Math.pow(k / 3, 2) : (max * k) / 3)) + '</text>');
    }
    out.push('</g>');
    vals.forEach(function (x, i) {
      var bh = Math.max(x.v > 0 ? 2 : 1, (spec.sqrt ? Math.sqrt(x.v / max) : x.v / max) * ih);
      var bx = padL + i * bw + gap / 2;
      out.push('<rect class="bar grow" style="--i:' + i + '" x="' + f1(bx) + '" y="' + f1(padT + ih - bh) + '" width="' + f1(bw - gap) + '" height="' + f1(bh) + '" fill="url(#' + id + (x.color || 'gold') + ')" data-tip="' + esc(x.tip || ('<b>' + VK.num(x.v) + '</b> ' + x.label)) + '"/>');
      if (!spec.noLabels && (vals.length <= 12 || i % Math.ceil(vals.length / 10) === 0)) out.push('<text x="' + f1(bx + (bw - gap) / 2) + '" y="' + (h - 6) + '" text-anchor="middle">' + esc(x.label) + '</text>');
    });
    out.push('</svg>');
    return out.join('');
  };

  // Donut. spec: { parts: [{ v, color, label }], size, center, sub }
  C.donut = function (spec) {
    var size = spec.size || 160;
    var r = size / 2 - 12;
    var cx = size / 2;
    var circ = 2 * Math.PI * r;
    var total = spec.parts.reduce(function (s, p) { return s + p.v; }, 0) || 1;
    var off = 0;
    var out = ['<svg class="vk-chart" width="' + size + '" height="' + size + '" viewBox="0 0 ' + size + ' ' + size + '" role="img" aria-label="' + esc(spec.label || '') + '">'];
    out.push('<circle cx="' + cx + '" cy="' + cx + '" r="' + r + '" fill="none" stroke="var(--vk-panel3)" stroke-width="14"/>');
    spec.parts.forEach(function (p, i) {
      var len = (p.v / total) * circ;
      out.push('<circle class="fadein" style="--i:' + i + ';transition:stroke-dasharray .8s,stroke-dashoffset .8s" cx="' + cx + '" cy="' + cx + '" r="' + r + '" fill="none" stroke="' + col(p.color) + '" stroke-width="14" stroke-dasharray="' + f1(Math.max(0, len - 2)) + ' ' + f1(circ) + '" stroke-dashoffset="' + f1(-off) + '" transform="rotate(-90 ' + cx + ' ' + cx + ')" data-tip="' + esc('<b>' + VK.pct(p.v / total) + '</b> ' + p.label) + '"/>');
      off += len;
    });
    if (spec.center !== undefined) {
      out.push('<text x="' + cx + '" y="' + (cx + 4) + '" text-anchor="middle" style="font:700 24px var(--vk-display);fill:var(--vk-ink)">' + esc(spec.center) + '</text>');
      out.push('<text x="' + cx + '" y="' + (cx + 22) + '" text-anchor="middle" style="font:600 9.5px var(--vk-mono);letter-spacing:.14em;fill:var(--vk-ink3)">' + esc(spec.sub || '') + '</text>');
    }
    out.push('</svg>');
    return out.join('');
  };

  // Sparkline. spec: { values: [numbers], color, h }
  C.spark = function (spec, w) {
    var h = spec.h || 36;
    var vals = spec.values || [];
    if (vals.length < 2) return '<svg class="vk-chart" width="' + w + '" height="' + h + '"></svg>';
    var max = Math.max.apply(null, vals);
    var min = Math.min.apply(null, vals);
    var pts = vals.map(function (v, i) { return [2 + (i / (vals.length - 1)) * (w - 4), 3 + (h - 6) * (1 - (v - min) / Math.max(1e-9, max - min))]; });
    var id = 's' + uid++;
    var d = smooth(pts);
    return '<svg class="vk-chart vk-spark" width="' + w + '" height="' + h + '" viewBox="0 0 ' + w + ' ' + h + '" aria-hidden="true"><defs>' + grad(id, col(spec.color), 0.35, 0) + '</defs>' +
      '<path class="area" d="' + d + 'L' + (w - 2) + ' ' + h + 'L2 ' + h + 'Z" fill="url(#' + id + ')"/><path class="line" d="' + d + '" stroke="' + col(spec.color) + '" stroke-width="1.8"/></svg>';
  };

  // Ring gauge. spec: { v (0..1), color, size, label, value }
  C.ring = function (spec) {
    var size = spec.size || 120;
    var r = size / 2 - 9;
    var circ = 2 * Math.PI * r;
    var ticks = [];
    for (var i = 0; i < 40; i++) {
      var a = (i / 40) * Math.PI * 2;
      ticks.push('<line x1="' + f1(size / 2 + Math.cos(a) * (r + 6)) + '" y1="' + f1(size / 2 + Math.sin(a) * (r + 6)) + '" x2="' + f1(size / 2 + Math.cos(a) * (r + 8)) + '" y2="' + f1(size / 2 + Math.sin(a) * (r + 8)) + '" stroke="var(--vk-line2)"/>');
    }
    return '<svg viewBox="0 0 ' + size + ' ' + size + '" aria-hidden="true">' + ticks.join('') +
      '<circle cx="' + size / 2 + '" cy="' + size / 2 + '" r="' + r + '" fill="none" stroke="var(--vk-panel3)" stroke-width="8"/>' +
      '<circle cx="' + size / 2 + '" cy="' + size / 2 + '" r="' + r + '" fill="none" stroke="' + col(spec.color) + '" stroke-width="8" stroke-linecap="butt" stroke-dasharray="' + f1(circ * VK.clamp(spec.v, 0, 1)) + ' ' + f1(circ) + '" style="transition:stroke-dasharray 1s var(--ease-out);filter:drop-shadow(0 0 6px ' + col(spec.color) + ')"/></svg>';
  };

  // False positive curve for a threshold. spec: { rule, value, h }
  C.fpcurve = function (spec, w) {
    var h = spec.h || 150;
    var rule = spec.rule;
    var padL = 46;
    var padB = 22;
    var padT = 10;
    var ih = h - padT - padB;
    var iw = w - padL - 10;
    var n = 60;
    var lo = Math.log10(1e-6);
    var hi = Math.log10(0.05);
    var X = function (v) { return padL + ((v - rule.min) / (rule.max - rule.min)) * iw; };
    var Y = function (p) { return padT + ih - ((Math.log10(VK.clamp(p, 1e-6, 0.05)) - lo) / (hi - lo)) * ih; };
    var pts = [];
    for (var i = 0; i <= n; i++) {
      var v = rule.min + ((rule.max - rule.min) * i) / n;
      pts.push([X(v), Y(VK.fpRate(rule, v))]);
    }
    var id = 'f' + uid++;
    var cur = spec.value;
    var cx = X(cur);
    var cy = Y(VK.fpRate(rule, cur));
    var out = ['<svg class="vk-chart" width="' + w + '" height="' + h + '" viewBox="0 0 ' + w + ' ' + h + '" role="img" aria-label="' + esc(spec.label || '') + '"><defs>' + grad(id, 'var(--vk-red)', 0.28, 0) + '</defs><g class="grid">'];
    [1e-6, 1e-5, 1e-4, 1e-3, 1e-2].forEach(function (p) {
      out.push('<line x1="' + padL + '" x2="' + (w - 10) + '" y1="' + f1(Y(p)) + '" y2="' + f1(Y(p)) + '"/><text x="' + (padL - 6) + '" y="' + f1(Y(p) + 3) + '" text-anchor="end">' + esc(VK.smallPct(p)) + '</text>');
    });
    out.push('<text x="' + padL + '" y="' + (h - 6) + '">' + esc(VK.num(rule.min, rule.step < 1 ? 2 : 0)) + '</text><text x="' + (w - 10) + '" y="' + (h - 6) + '" text-anchor="end">' + esc(VK.num(rule.max, rule.step < 1 ? 2 : 0) + ' ' + rule.unit) + '</text></g>');
    var line = smooth(pts);
    out.push('<path class="area" d="' + line + 'L' + f1(pts[n][0]) + ' ' + (padT + ih) + 'L' + f1(pts[0][0]) + ' ' + (padT + ih) + 'Z" fill="url(#' + id + ')"/>');
    out.push('<path class="line" d="' + line + '" stroke="var(--vk-red)"/>');
    var dx = rule.dir === 'below' ? cx - padL : w - 10 - cx;
    out.push('<rect x="' + f1(rule.dir === 'below' ? padL : cx) + '" y="' + padT + '" width="' + f1(Math.max(0, dx)) + '" height="' + ih + '" fill="var(--vk-gold)" opacity=".06"/>');
    out.push('<line x1="' + f1(cx) + '" x2="' + f1(cx) + '" y1="' + padT + '" y2="' + (padT + ih) + '" stroke="var(--vk-gold)" stroke-width="1.5"/>');
    out.push('<circle cx="' + f1(cx) + '" cy="' + f1(cy) + '" r="5" fill="var(--vk-gold)" stroke="var(--vk-panel)" stroke-width="2"/>');
    var label = VK.smallPct(VK.fpRate(rule, cur));
    var lx = cx > w - 90 ? cx - 8 : cx + 8;
    out.push('<text x="' + f1(lx) + '" y="' + f1(Math.max(padT + 10, cy - 8)) + '" text-anchor="' + (cx > w - 90 ? 'end' : 'start') + '" style="font:700 11px var(--vk-mono);fill:var(--vk-gold-text)">' + esc(label) + '</text>');
    out.push('</svg>');
    return out.join('');
  };

  // Aim model score distributions with a decision threshold.
  C.dist = function (spec, w) {
    var h = spec.h || 200;
    var padL = 10;
    var padB = 22;
    var padT = 12;
    var ih = h - padT - padB;
    var iw = w - padL * 2;
    var clean = spec.clean;
    var cheat = spec.cheat;
    var n = clean.length;
    var max = Math.max.apply(null, clean.concat(cheat));
    var X = function (i) { return padL + (i / (n - 1)) * iw; };
    var Y = function (v) { return padT + ih - Math.sqrt(v / max) * ih; };
    var thr = spec.threshold;
    var tx = padL + thr * iw;
    var id = 'd' + uid++;
    var path = function (arr) { return smooth(arr.map(function (v, i) { return [X(i), Y(v)]; })); };
    var out = ['<svg class="vk-chart" width="' + w + '" height="' + h + '" viewBox="0 0 ' + w + ' ' + h + '" role="img" aria-label="' + esc(spec.label || '') + '"><defs>' + grad(id + 'a', 'var(--vk-green)', 0.4, 0.02) + grad(id + 'b', 'var(--vk-red)', 0.45, 0.02) +
      '<clipPath id="' + id + 'r"><rect x="' + f1(tx) + '" y="0" width="' + f1(w) + '" height="' + h + '"/></clipPath></defs><g class="grid">'];
    for (var k = 0; k <= 10; k += 2) out.push('<line x1="' + f1(padL + (k / 10) * iw) + '" x2="' + f1(padL + (k / 10) * iw) + '" y1="' + padT + '" y2="' + (padT + ih) + '"/><text x="' + f1(padL + (k / 10) * iw) + '" y="' + (h - 6) + '" text-anchor="' + (k === 0 ? 'start' : k === 10 ? 'end' : 'middle') + '">' + (k / 10).toFixed(1) + '</text>');
    out.push('<line class="base" x1="' + padL + '" x2="' + (w - padL) + '" y1="' + (padT + ih) + '" y2="' + (padT + ih) + '"/></g>');
    var base = 'L' + f1(X(n - 1)) + ' ' + (padT + ih) + 'L' + padL + ' ' + (padT + ih) + 'Z';
    out.push('<path class="area" d="' + path(clean) + base + '" fill="url(#' + id + 'a)" opacity=".5"/>');
    out.push('<path class="area" d="' + path(cheat) + base + '" fill="url(#' + id + 'b)" opacity=".5"/>');
    out.push('<g clip-path="url(#' + id + 'r)"><path d="' + path(clean) + base + '" fill="var(--vk-green)" opacity=".55"/><path d="' + path(cheat) + base + '" fill="var(--vk-red)" opacity=".35"/></g>');
    out.push('<path class="line" d="' + path(clean) + '" stroke="var(--vk-green)"/><path class="line" d="' + path(cheat) + '" stroke="var(--vk-red)"/>');
    out.push('<line x1="' + f1(tx) + '" x2="' + f1(tx) + '" y1="' + (padT - 4) + '" y2="' + (padT + ih) + '" stroke="var(--vk-gold)" stroke-width="2" style="filter:drop-shadow(0 0 4px var(--vk-gold))"/>');
    out.push('<path d="M' + f1(tx - 6) + ' ' + (padT - 10) + 'h12l-6 7z" fill="var(--vk-gold)"/>');
    out.push('</svg>');
    return out.join('');
  };

  // Aim trace: view yaw against target yaw, error and shots over time.
  C.trace = function (spec, w) {
    var h = spec.h || 190;
    var frames = spec.frames || [];
    if (!frames.length) return '<svg class="vk-chart" width="' + w + '" height="' + h + '"></svg>';
    var padL = 40;
    var padR = 8;
    var top = 10;
    var laneA = Math.round((h - 34) * 0.62);
    var laneB = h - 34 - laneA - 8;
    var iw = w - padL - padR;
    var T = frames[frames.length - 1].t || 1;
    var X = function (t) { return padL + (t / T) * iw; };
    var yaws = frames.map(function (f) { return f.yaw; }).concat(frames.map(function (f) { return f.tyaw; }));
    var ymin = Math.min.apply(null, yaws) - 3;
    var ymax = Math.max.apply(null, yaws) + 3;
    var YA = function (v) { return top + laneA - ((v - ymin) / (ymax - ymin)) * laneA; };
    var emax = 12;
    var bTop = top + laneA + 8;
    var YB = function (e) { return bTop + laneB - (Math.min(e, emax) / emax) * laneB; };
    var out = ['<svg class="vk-chart" width="' + w + '" height="' + h + '" viewBox="0 0 ' + w + ' ' + h + '" role="img" aria-label="' + esc(spec.label || '') + '"><g class="grid">'];
    [0, 0.5, 1].forEach(function (k) {
      var y = top + laneA * k;
      out.push('<line x1="' + padL + '" x2="' + (w - padR) + '" y1="' + f1(y) + '" y2="' + f1(y) + '"/><text x="' + (padL - 6) + '" y="' + f1(y + 3) + '" text-anchor="end">' + Math.round(ymax - (ymax - ymin) * k) + '&#176;</text>');
    });
    out.push('<line class="base" x1="' + padL + '" x2="' + (w - padR) + '" y1="' + (bTop + laneB) + '" y2="' + (bTop + laneB) + '"/><text x="' + (padL - 6) + '" y="' + (bTop + 6) + '" text-anchor="end">' + emax + '&#176;</text>');
    for (var s = 0; s <= 6; s++) out.push('<text x="' + f1(X((T * s) / 6)) + '" y="' + (h - 6) + '" text-anchor="' + (s === 0 ? 'start' : s === 6 ? 'end' : 'middle') + '">' + ((T * s) / 6000).toFixed(1) + 's</text>');
    out.push('</g>');
    // On target band
    var runs = [];
    var start = null;
    frames.forEach(function (f, i) {
      if (f.on && start === null) start = f.t;
      if ((!f.on || i === frames.length - 1) && start !== null) { runs.push([start, f.t]); start = null; }
    });
    runs.forEach(function (rn) { out.push('<rect x="' + f1(X(rn[0])) + '" y="' + top + '" width="' + f1(Math.max(1, X(rn[1]) - X(rn[0]))) + '" height="' + laneA + '" fill="var(--vk-green)" opacity=".08"/>'); });
    out.push('<path class="line" d="' + straight(frames.map(function (f) { return [X(f.t), YA(f.tyaw)]; })) + '" stroke="var(--vk-cyan)" stroke-dasharray="4 3" stroke-width="1.6"/>');
    out.push('<path class="line" d="' + straight(frames.map(function (f) { return [X(f.t), YA(f.yaw)]; })) + '" stroke="var(--vk-gold)" stroke-width="1.8"/>');
    var errPts = frames.map(function (f) { return [X(f.t), YB(f.err)]; });
    out.push('<path d="' + straight(errPts) + 'L' + f1(X(T)) + ' ' + (bTop + laneB) + 'L' + padL + ' ' + (bTop + laneB) + 'Z" fill="var(--vk-violet)" opacity=".28"/>');
    out.push('<path class="line" d="' + straight(errPts) + '" stroke="var(--vk-violet)" stroke-width="1.3"/>');
    frames.forEach(function (f) {
      if (f.shot) out.push('<line x1="' + f1(X(f.t)) + '" x2="' + f1(X(f.t)) + '" y1="' + (bTop - 6) + '" y2="' + (bTop + laneB) + '" stroke="var(--vk-ink2)" stroke-width="1.2" data-tip="' + esc('<b>' + VK.t('replay.shot') + '</b> ' + (f.t / 1000).toFixed(2) + 's') + '"/>');
      if (f.snap) out.push('<path d="M' + f1(X(f.t)) + ' ' + (top + 2) + 'l5 5-5 5-5-5z" fill="var(--vk-red)" data-tip="' + esc('<b>' + VK.t('replay.snap') + '</b> ' + (f.t / 1000).toFixed(2) + 's') + '"/>');
    });
    var cx = X(spec.t || 0);
    out.push('<line x1="' + f1(cx) + '" x2="' + f1(cx) + '" y1="' + (top - 4) + '" y2="' + (bTop + laneB) + '" stroke="var(--vk-ink)" stroke-width="1.5"/><path d="M' + f1(cx - 5) + ' ' + (top - 8) + 'h10l-5 6z" fill="var(--vk-ink)"/>');
    out.push('</svg>');
    return out.join('');
  };

  // Morph: update `to` into `from` in place when the structure matches.
  function morph(from, to) {
    if (from.nodeType !== to.nodeType || from.nodeName !== to.nodeName) {
      from.replaceWith(to);
      return;
    }
    if (from.nodeType === 3) {
      if (from.nodeValue !== to.nodeValue) from.nodeValue = to.nodeValue;
      return;
    }
    if (from.nodeType !== 1) return;
    var i;
    for (i = from.attributes.length - 1; i >= 0; i--) {
      var n = from.attributes[i].name;
      if (!to.hasAttribute(n)) from.removeAttribute(n);
    }
    for (i = 0; i < to.attributes.length; i++) {
      var a = to.attributes[i];
      if (from.getAttribute(a.name) !== a.value) from.setAttribute(a.name, a.value);
    }
    var fc = from.childNodes;
    var tc = to.childNodes;
    if (fc.length !== tc.length) {
      from.replaceChildren.apply(from, Array.prototype.slice.call(tc));
      return;
    }
    var pairs = [];
    for (i = 0; i < tc.length; i++) pairs.push([fc[i], tc[i]]);
    pairs.forEach(function (p) { morph(p[0], p[1]); });
  }

  function parse(svg) {
    if (svg.indexOf('xmlns=') < 0) svg = svg.replace('<svg ', '<svg xmlns="http://www.w3.org/2000/svg" ');
    var doc = new DOMParser().parseFromString(svg, 'image/svg+xml');
    return document.importNode(doc.documentElement, true);
  }

  function render(el) {
    var spec = el.__spec;
    if (!spec || !C[spec.kind]) return;
    var w = Math.max(60, Math.floor(el.clientWidth || spec.w || 300));
    var svg = parse(C[spec.kind](spec, w));
    var cur = el.querySelector(':scope > svg');
    if (cur && cur.getAttribute('width') === String(w)) {
      // No intro animation on updates.
      svg.querySelectorAll('.draw,.grow,.fadein').forEach(function (n) { n.classList.remove('draw', 'grow', 'fadein'); });
      morph(cur, svg);
    } else {
      if (cur) cur.remove();
      el.insertBefore(svg, el.firstChild);
    }
  }

  function tipHandlers(el) {
    var tip = document.createElement('div');
    tip.className = 'vk-tip';
    tip.hidden = true;
    tip.setAttribute('role', 'tooltip');
    el.appendChild(tip);
    el.addEventListener('mousemove', function (e) {
      var t = e.target.closest && e.target.closest('[data-tip]');
      if (!t || !el.contains(t)) { tip.hidden = true; return; }
      var box = el.getBoundingClientRect();
      tip.innerHTML = t.getAttribute('data-tip');
      tip.hidden = false;
      var x = VK.clamp(e.clientX - box.left, 60, box.width - 60);
      tip.style.left = x + 'px';
      tip.style.top = e.clientY - box.top + 'px';
    });
    el.addEventListener('mouseleave', function () { tip.hidden = true; });
  }

  VK.registerCharts = function (V) {
    V.directive('chart', {
      mounted: function (el, b) {
        el.classList.add('vk-chart-wrap');
        el.__spec = b.value;
        tipHandlers(el);
        render(el);
        if (window.ResizeObserver) {
          var last = el.clientWidth;
          el.__ro = new ResizeObserver(function () {
            if (Math.abs(el.clientWidth - last) > 4) { last = el.clientWidth; render(el); }
          });
          el.__ro.observe(el);
        }
      },
      updated: function (el, b) {
        el.__spec = b.value;
        render(el);
      },
      unmounted: function (el) { if (el.__ro) el.__ro.disconnect(); }
    });
  };
})();
