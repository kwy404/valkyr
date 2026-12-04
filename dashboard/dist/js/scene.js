/* Live match map and replay view, drawn as SVG and updated in place so
   players glide between server snapshots instead of jumping. */
(function () {
  'use strict';
  var VK = window.VK;
  var NS = 'http://www.w3.org/2000/svg';

  function el(tag, attrs, parent) {
    var n = document.createElementNS(NS, tag);
    if (attrs) Object.keys(attrs).forEach(function (k) { n.setAttribute(k, attrs[k]); });
    if (parent) parent.appendChild(n);
    return n;
  }

  // Match map -------------------------------------------------------------------
  function buildMap(host, spec) {
    host.innerHTML = '';
    var m = spec.match;
    var layout = VK.MAPS[m.map] || VK.MAPS.basalt;
    var svg = el('svg', { viewBox: '0 0 100 78', class: 'vk-map', role: 'img', 'aria-label': spec.label || layout.name }, host);
    var defs = el('defs', null, svg);
    var rg = el('radialGradient', { id: 'vkfloor' }, defs);
    el('stop', { offset: '0', 'stop-color': 'var(--vk-gold)', 'stop-opacity': '.08' }, rg);
    el('stop', { offset: '1', 'stop-color': 'var(--vk-gold)', 'stop-opacity': '0' }, rg);
    el('rect', { x: 0, y: 0, width: 100, height: 78, fill: 'url(#vkfloor)' }, svg);
    var grid = el('g', { class: 'floor-grid' }, svg);
    for (var x = 5; x < 100; x += 5) el('line', { x1: x, x2: x, y1: 0, y2: 78, 'stroke-width': 0.15 }, grid);
    for (var y = 5; y < 78; y += 5) el('line', { x1: 0, x2: 100, y1: y, y2: y, 'stroke-width': 0.15 }, grid);
    layout.sites.forEach(function (s) {
      el('circle', { cx: s.x, cy: s.y, r: s.r, class: 'site', 'stroke-width': 0.4 }, svg);
      var t = el('text', { x: s.x, y: s.y + 1.4, 'text-anchor': 'middle', class: 'site-label' }, svg);
      t.textContent = s.k;
    });
    var walls = el('g', null, svg);
    layout.walls.forEach(function (w) { el('rect', { x: w[0], y: w[1], width: w[2], height: w[3], class: 'wall', rx: 0.4 }, walls); });
    host.__shots = el('g', null, svg);
    host.__players = el('g', null, svg);
    host.__nodes = {};
    host.__matchId = m.id;
    host.__svg = svg;
    svg.addEventListener('click', function (e) {
      var g = e.target.closest('g.p');
      if (g && host.__spec && host.__spec.obj) host.__spec.obj[host.__spec.key] = Number(g.dataset.id);
    });
  }

  function playerNode(host, p) {
    var g = el('g', { class: 'p ' + p.team, 'data-id': p.id }, host.__players);
    g.style.cursor = 'pointer';
    var rot = el('g', null, g);
    el('path', { d: 'M0 0 L9 -3.6 A9.7 9.7 0 0 1 9 3.6 Z', class: 'cone' }, rot);
    el('circle', { r: 2.8, class: 'ring' }, g);
    el('circle', { r: 1.5, class: 'body' }, g);
    var lbl = el('text', { y: -2.8, 'text-anchor': 'middle', class: 'lbl' }, g);
    lbl.textContent = p.name.length > 11 ? p.name.slice(0, 10) + '.' : p.name;
    host.__nodes[p.id] = { g: g, rot: rot };
    return host.__nodes[p.id];
  }

  function updateMap(host, spec) {
    host.__spec = spec;
    var m = spec.match;
    if (!m) return;
    if (host.__matchId !== m.id) buildMap(host, spec);
    var seen = {};
    m.players.forEach(function (p) {
      var n = host.__nodes[p.id] || playerNode(host, p);
      seen[p.id] = 1;
      n.g.style.transform = 'translate(' + p.x.toFixed(2) + 'px,' + p.y.toFixed(2) + 'px)';
      n.rot.setAttribute('transform', 'rotate(' + Math.round(p.yaw) + ')');
      n.g.classList.toggle('dead', !p.alive);
      n.g.classList.toggle('sus', p.susp >= 0.7);
      n.g.classList.toggle('sel', p.id === spec.sel);
    });
    Object.keys(host.__nodes).forEach(function (id) {
      if (!seen[id]) { host.__nodes[id].g.remove(); delete host.__nodes[id]; }
    });
    host.__shots.innerHTML = '';
    (m.shots || []).forEach(function (s) {
      el('line', { x1: s.x1, y1: s.y1, x2: s.x2, y2: s.y2, class: 'shot' }, host.__shots);
    });
  }

  // Replay view ---------------------------------------------------------------------
  var W = 320;
  var H = 160;
  var PPD = W / 90; // 90 degree field of view

  function buildReplay(host) {
    host.innerHTML = '';
    var svg = el('svg', { viewBox: '0 0 ' + W + ' ' + H, preserveAspectRatio: 'xMidYMid slice', role: 'img' }, host);
    var defs = el('defs', null, svg);
    var sky = el('linearGradient', { id: 'vksky', x1: 0, y1: 0, x2: 0, y2: 1 }, defs);
    el('stop', { offset: '0', 'stop-color': '#0b1220' }, sky);
    el('stop', { offset: '1', 'stop-color': '#223049' }, sky);
    var ground = el('linearGradient', { id: 'vkground', x1: 0, y1: 0, x2: 0, y2: 1 }, defs);
    el('stop', { offset: '0', 'stop-color': '#1b2436' }, ground);
    el('stop', { offset: '1', 'stop-color': '#0a0e16' }, ground);
    var glow = el('radialGradient', { id: 'vkflash' }, defs);
    el('stop', { offset: '0', 'stop-color': '#ffd479', 'stop-opacity': '.9' }, glow);
    el('stop', { offset: '1', 'stop-color': '#ffd479', 'stop-opacity': '0' }, glow);
    var world = el('g', null, svg);
    host.__sky = el('rect', { x: -10, y: -200, width: W + 20, height: 600, fill: 'url(#vksky)' }, world);
    host.__ground = el('rect', { x: -10, y: 80, width: W + 20, height: 400, fill: 'url(#vkground)' }, world);
    host.__horizon = el('line', { x1: 0, x2: W, y1: 80, y2: 80, stroke: 'rgba(120,160,220,.35)', 'stroke-width': 0.6 }, world);
    host.__blocks = el('g', null, world);
    var r = VK.rng(42);
    host.__blockData = [];
    for (var i = 0; i < 26; i++) host.__blockData.push({ yaw: -130 + i * 10 + r.range(-3, 3), w: r.range(14, 40), h: r.range(14, 60), d: r.range(0.5, 1) });
    host.__blockData.forEach(function (b) {
      b.node = el('rect', { fill: 'rgba(40,56,84,' + (0.4 + b.d * 0.5).toFixed(2) + ')', stroke: 'rgba(120,160,220,.18)', 'stroke-width': 0.5 }, host.__blocks);
    });
    host.__trail = el('path', { fill: 'none', stroke: 'rgba(255,212,121,.75)', 'stroke-width': 1, 'stroke-dasharray': '2 2' }, svg);
    var tgt = el('g', null, svg);
    host.__target = tgt;
    el('rect', { x: -6, y: -9, width: 12, height: 26, rx: 5, fill: '#ff5a76', opacity: '.92' }, tgt);
    el('circle', { cx: 0, cy: -14, r: 4.6, fill: '#ff8ea1' }, tgt);
    el('rect', { x: -8, y: -19.5, width: 16, height: 39, fill: 'none', stroke: 'rgba(255,120,140,.7)', 'stroke-width': 0.6, 'stroke-dasharray': '2 2' }, tgt);
    host.__flash = el('circle', { cx: W / 2, cy: H / 2, r: 18, fill: 'url(#vkflash)', opacity: 0 }, svg);
    var ch = el('g', { stroke: '#ffd479', 'stroke-width': 1.2 }, svg);
    el('line', { x1: W / 2 - 9, x2: W / 2 - 3, y1: H / 2, y2: H / 2 }, ch);
    el('line', { x1: W / 2 + 3, x2: W / 2 + 9, y1: H / 2, y2: H / 2 }, ch);
    el('line', { x1: W / 2, x2: W / 2, y1: H / 2 - 9, y2: H / 2 - 3 }, ch);
    el('line', { x1: W / 2, x2: W / 2, y1: H / 2 + 3, y2: H / 2 + 9 }, ch);
    el('circle', { cx: W / 2, cy: H / 2, r: 0.9, fill: '#ffd479', stroke: 'none' }, ch);
    host.__hudL = el('text', { x: 10, y: 16, class: 'hudtxt' }, svg);
    host.__hudR = el('text', { x: W - 10, y: 16, class: 'hudtxt', 'text-anchor': 'end' }, svg);
    host.__state = el('text', { x: W / 2, y: H - 12, class: 'hudtxt', 'text-anchor': 'middle' }, svg);
    var frame = el('g', { stroke: 'rgba(255,212,121,.5)', 'stroke-width': 1, fill: 'none' }, svg);
    el('path', { d: 'M6 22V6h16M' + (W - 22) + ' 6h16v16M6 ' + (H - 22) + 'v16h16M' + (W - 22) + ' ' + (H - 6) + 'h16v-16' }, frame);
    host.__built = true;
  }

  function updateReplay(host, spec) {
    var frames = spec.frames || [];
    if (!frames.length) return;
    if (!host.__built) buildReplay(host);
    var idx = VK.clamp(Math.round(((spec.t || 0) / 1000) * 30), 0, frames.length - 1);
    var f = frames[idx];
    var cy = H / 2 + f.pitch * PPD;
    host.__horizon.setAttribute('y1', cy);
    host.__horizon.setAttribute('y2', cy);
    host.__ground.setAttribute('y', cy);
    host.__blockData.forEach(function (b) {
      var x = W / 2 + (b.yaw - f.yaw) * PPD * b.d;
      b.node.setAttribute('x', (x - b.w / 2).toFixed(1));
      b.node.setAttribute('y', (cy - b.h * b.d).toFixed(1));
      b.node.setAttribute('width', b.w.toFixed(1));
      b.node.setAttribute('height', (b.h * b.d).toFixed(1));
    });
    var tx = W / 2 + (f.tyaw - f.yaw) * PPD;
    var ty = H / 2 + (f.pitch - f.tpitch) * PPD + 2;
    host.__target.setAttribute('transform', 'translate(' + tx.toFixed(1) + ' ' + ty.toFixed(1) + ')');
    // Where the crosshair was, relative to where the target is now.
    var pts = [];
    for (var i = Math.max(0, idx - 14); i <= idx; i++) {
      var g = frames[i];
      pts.push([tx - (g.tyaw - g.yaw) * PPD, ty - (g.pitch - g.tpitch) * PPD - 2]);
    }
    host.__trail.setAttribute('d', pts.map(function (p, j) { return (j ? 'L' : 'M') + p[0].toFixed(1) + ' ' + p[1].toFixed(1); }).join(''));
    var shot = false;
    var snap = false;
    for (var k = Math.max(0, idx - 3); k <= idx; k++) { if (frames[k].shot) shot = true; if (frames[k].snap) snap = true; }
    host.__flash.setAttribute('opacity', shot ? '1' : '0');
    host.__hudL.textContent = 'T+' + (f.t / 1000).toFixed(2) + 's  YAW ' + f.yaw.toFixed(1) + '  PITCH ' + f.pitch.toFixed(1);
    host.__hudR.textContent = 'ERR ' + f.err.toFixed(2) + ' DEG';
    host.__state.textContent = snap ? (spec.snapText || 'SNAP') : f.on ? (spec.onText || 'ON TARGET') : '';
    host.__state.setAttribute('fill', snap ? '#ff5a76' : '#5be6a8');
    host.__state.style.fill = snap ? '#ff5a76' : '#5be6a8';
  }

  VK.registerScenes = function (V) {
    V.directive('map', {
      mounted: function (host, b) { if (b.value && b.value.match) { buildMap(host, b.value); updateMap(host, b.value); } },
      updated: function (host, b) { if (b.value && b.value.match) updateMap(host, b.value); }
    });
    V.directive('replay', {
      mounted: function (host, b) { buildReplay(host); updateReplay(host, b.value || {}); },
      updated: function (host, b) { updateReplay(host, b.value || {}); }
    });
  };
})();
