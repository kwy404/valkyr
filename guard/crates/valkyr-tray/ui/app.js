// Valkyr companion dashboard. Plain script, no dependencies, no network.
// All visible text comes from the translation files through t().
(function () {
  "use strict";

  var S = {
    lang: "en",
    strings: {},
    settings: { theme: "system", autostart: true, language: null },
    snapshot: { connected: false, status: null, sessions: [], games: [], privacy: [], logs: [], last_error: null, answers: 0 },
    platform: "windows",
    langs: [],
    page: "overview",
    seenAnswers: 0,
    consentOpen: false,
    consentChecked: false
  };
  var PAGES = ["overview", "sessions", "games", "privacy", "kernel", "settings", "logs"];
  var LOCALES = { en: "en", pt: "pt-BR", es: "es", ja: "ja" };
  var $ = function (sel, root) { return (root || document).querySelector(sel); };
  var $$ = function (sel, root) { return Array.prototype.slice.call((root || document).querySelectorAll(sel)); };

  function post(msg) {
    if (window.ipc && window.ipc.postMessage) window.ipc.postMessage(JSON.stringify(msg));
  }

  function esc(s) {
    return String(s == null ? "" : s).replace(/[&<>"']/g, function (c) {
      return { "&": "&amp;", "<": "&lt;", ">": "&gt;", "\"": "&quot;", "'": "&#39;" }[c];
    });
  }

  function t(key, args) {
    var s = S.strings[key];
    if (s == null) s = key;
    if (args) Object.keys(args).forEach(function (k) { s = s.split("{" + k + "}").join(args[k]); });
    return s;
  }
  function te(key, args) { return esc(t(key, args)); }

  function locale() { return LOCALES[S.lang] || "en"; }

  function fmtDate(unix) {
    try { return new Intl.DateTimeFormat(locale(), { dateStyle: "medium", timeStyle: "short" }).format(new Date(unix * 1000)); }
    catch (e) { return new Date(unix * 1000).toLocaleString(); }
  }

  function fmtRelative(unix) {
    var diff = unix - Date.now() / 1000;
    var abs = Math.abs(diff);
    if (abs < 45) return t("time.just_now");
    var units = [["day", 86400], ["hour", 3600], ["minute", 60]];
    for (var i = 0; i < units.length; i++) {
      if (abs >= units[i][1] || i === units.length - 1) {
        try { return new Intl.RelativeTimeFormat(locale(), { numeric: "auto" }).format(Math.round(diff / units[i][1]), units[i][0]); }
        catch (e) { return fmtDate(unix); }
      }
    }
    return fmtDate(unix);
  }

  function fmtDuration(seconds) {
    seconds = Math.max(0, Math.round(seconds));
    var h = Math.floor(seconds / 3600), m = Math.floor((seconds % 3600) / 60);
    function unit(v, u) {
      try { return new Intl.NumberFormat(locale(), { style: "unit", unit: u, unitDisplay: "narrow" }).format(v); }
      catch (e) { return v + u.charAt(0); }
    }
    if (h > 0) return unit(h, "hour") + " " + unit(m, "minute");
    if (m > 0) return unit(m, "minute");
    return unit(seconds, "second");
  }

  function fmtNum(n) {
    try { return new Intl.NumberFormat(locale()).format(n); } catch (e) { return String(n); }
  }

  function hash(str) {
    var h = 2166136261;
    for (var i = 0; i < str.length; i++) { h ^= str.charCodeAt(i); h = Math.imul(h, 16777619); }
    return h >>> 0;
  }

  function initials(name) {
    var words = String(name || "?").trim().split(/\s+/);
    var a = words[0] ? words[0].charAt(0) : "?";
    var b = words[1] ? words[1].charAt(0) : "";
    return (a + b).toUpperCase();
  }

  function gradientFor(id) {
    var h = hash(id);
    var h1 = h % 360, h2 = (h1 + 40 + (h >> 9) % 80) % 360;
    return "linear-gradient(140deg, hsl(" + h1 + " 80% 60%), hsl(" + h2 + " 75% 45%))";
  }

  /* ------------------------------------------------------------ theme */

  var media = window.matchMedia ? window.matchMedia("(prefers-color-scheme: light)") : null;
  function applyTheme() {
    var th = S.settings.theme;
    if (th !== "dark" && th !== "light") th = media && media.matches ? "light" : "dark";
    document.documentElement.setAttribute("data-theme", th);
  }
  if (media && media.addEventListener) media.addEventListener("change", applyTheme);

  /* ------------------------------------------------------------ state */

  function tierState() {
    var snap = S.snapshot, st = snap.status;
    if (!snap.connected || !st) return "offline";
    if (st.state === "issue") return "issue";
    if (st.game) return "game";
    if (st.update) return "update";
    return "protected";
  }

  function kernelEnabled() {
    var st = S.snapshot.status;
    return !!(st && st.kernel && st.kernel.consent && st.kernel.consent.kernel_opt_in);
  }

  function kernelUnsupported() {
    var st = S.snapshot.status;
    return !st || (st.kernel.availability.state === "unsupported");
  }

  /* ------------------------------------------------------------ art */

  function emblem(state) {
    var sweep = state === "game"
      ? '<g class="sweep"><path d="M150 46 A104 104 0 0 1 254 150" fill="none" stroke="url(#e-sweep)" stroke-width="3" stroke-linecap="round"/></g>'
      : "";
    var mark = state === "issue"
      ? '<path d="M150 108 V160" stroke="#000" stroke-width="16" stroke-linecap="round"/><circle cx="150" cy="186" r="10" fill="#000"/>'
      : state === "offline"
        ? '<path d="M132 110 V170 M168 110 V170" stroke="#000" stroke-width="16" stroke-linecap="round"/>'
        : '<path d="M118 122 L150 172 L182 122" fill="none" stroke="#000" stroke-width="17" stroke-linecap="round" stroke-linejoin="round"/>';
    var sparks = "";
    for (var i = 0; i < 9; i++) {
      var a = (i / 9) * Math.PI * 2 + 0.4, r = 118 + (i % 3) * 12;
      sparks += '<circle class="spark" cx="' + (150 + Math.cos(a) * r).toFixed(1) + '" cy="' + (150 + Math.sin(a) * r).toFixed(1) + '" r="' + (i % 3 === 0 ? 2.4 : 1.5) + '" fill="url(#e-shield)"/>';
    }
    return '' +
      '<svg class="emblem" viewBox="0 0 300 300" aria-hidden="true">' +
      '<defs>' +
      '<radialGradient id="e-glow" cx="50%" cy="48%" r="50%"><stop offset="0" class="stop-a" stop-opacity=".55"/><stop offset="1" class="stop-b" stop-opacity="0"/></radialGradient>' +
      '<linearGradient id="e-shield" x1=".15" y1="0" x2=".85" y2="1"><stop offset="0" class="stop-a"/><stop offset="1" class="stop-b"/></linearGradient>' +
      '<linearGradient id="e-hl" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".55"/><stop offset=".5" stop-color="#fff" stop-opacity="0"/></linearGradient>' +
      '<linearGradient id="e-rim" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".9"/><stop offset=".5" stop-color="#fff" stop-opacity=".05"/><stop offset="1" stop-color="#fff" stop-opacity=".5"/></linearGradient>' +
      '<linearGradient id="e-beam" x1="0" y1="0" x2="0" y2="1"><stop offset="0" class="stop-a" stop-opacity=".5"/><stop offset="1" class="stop-b" stop-opacity="0"/></linearGradient>' +
      '<linearGradient id="e-sweep" x1="0" y1="0" x2="1" y2="1"><stop offset="0" class="stop-a" stop-opacity="0"/><stop offset="1" class="stop-a"/></linearGradient>' +
      '<mask id="e-cut"><rect width="300" height="300" fill="#fff"/>' + mark + '</mask>' +
      '<filter id="e-soft" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur stdDeviation="10"/></filter>' +
      '</defs>' +
      '<circle cx="150" cy="148" r="140" fill="url(#e-glow)"/>' +
      '<ellipse class="beam" cx="150" cy="268" rx="70" ry="10" fill="url(#e-beam)" filter="url(#e-soft)"/>' +
      '<g class="orbit"><circle cx="150" cy="150" r="128" fill="none" stroke="url(#e-shield)" stroke-opacity=".35" stroke-width="1.2" stroke-dasharray="2 9"/><circle cx="278" cy="150" r="4" fill="url(#e-shield)"/></g>' +
      '<g class="orbit orbit-2"><circle cx="150" cy="150" r="104" fill="none" stroke="url(#e-shield)" stroke-opacity=".25" stroke-width="1"/><circle cx="46" cy="150" r="3" fill="url(#e-shield)"/><circle cx="150" cy="46" r="2.4" fill="url(#e-shield)"/></g>' +
      sweep + sparks +
      '<g class="float">' +
      '<path d="M150 62 222 88V146C222 196 192 228 150 248 108 228 78 196 78 146V88Z" fill="url(#e-shield)" opacity=".35" filter="url(#e-soft)" transform="translate(0 10)"/>' +
      '<g mask="url(#e-cut)">' +
      '<path d="M150 62 222 88V146C222 196 192 228 150 248 108 228 78 196 78 146V88Z" fill="url(#e-shield)"/>' +
      '<path d="M150 62 222 88V146C222 196 192 228 150 248 108 228 78 196 78 146V88Z" fill="url(#e-hl)"/>' +
      '<path d="M150 74 210 96V146C210 189 185 216 150 234" fill="none" stroke="#fff" stroke-opacity=".18" stroke-width="2"/>' +
      '</g>' +
      '<path d="M150 62 222 88V146C222 196 192 228 150 248 108 228 78 196 78 146V88Z" fill="none" stroke="url(#e-rim)" stroke-width="2.2" opacity=".7"/>' +
      '</g>' +
      '</svg>';
  }

  function spotTrust() {
    return '<svg class="spot" viewBox="0 0 80 80" aria-hidden="true"><defs><linearGradient id="st-a" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#4f9dff"/><stop offset="1" stop-color="#3157ff"/></linearGradient><linearGradient id="st-b" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#2ee6b6"/><stop offset="1" stop-color="#10a08a"/></linearGradient></defs>' +
      '<rect x="6" y="10" width="68" height="62" rx="16" fill="url(#st-a)" opacity=".16"/>' +
      '<path d="M40 18v40M24 58h32" stroke="url(#st-a)" stroke-width="4" stroke-linecap="round"/>' +
      '<path d="M18 28h44" stroke="url(#st-a)" stroke-width="4" stroke-linecap="round"/>' +
      '<path d="M18 28l-8 16h16zM62 28l-8 16h16z" fill="url(#st-a)" opacity=".85"/>' +
      '<path d="M10 44a8 4 0 0 0 16 0M54 44a8 4 0 0 0 16 0" fill="url(#st-a)"/>' +
      '<circle cx="58" cy="60" r="11" fill="url(#st-b)"/><path d="m53 60 3.5 3.5L63 57" fill="none" stroke="#fff" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/></svg>';
  }

  function spotIntegrity() {
    return '<svg class="spot" viewBox="0 0 80 80" aria-hidden="true"><defs><linearGradient id="si-a" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#2ee6b6"/><stop offset="1" stop-color="#1592ff"/></linearGradient></defs>' +
      '<rect x="14" y="8" width="44" height="58" rx="9" fill="url(#si-a)" opacity=".18"/>' +
      '<rect x="20" y="14" width="44" height="58" rx="9" fill="none" stroke="url(#si-a)" stroke-width="2.4"/>' +
      '<path d="M28 26h22M28 33h28M28 40h16" stroke="url(#si-a)" stroke-width="2.6" stroke-linecap="round" opacity=".7"/>' +
      '<g fill="none" stroke="url(#si-a)" stroke-width="2.2" stroke-linecap="round"><path d="M50 50a8 8 0 0 1 16 0v4"/><path d="M53.5 54v-4a4.5 4.5 0 0 1 9 0v6"/><path d="M58 50v8"/><path d="M46 56v-6a12 12 0 0 1 3-8"/></g></svg>';
  }

  function spotKernel() {
    return '<svg class="spot" viewBox="0 0 160 160" aria-hidden="true"><defs><linearGradient id="sk-a" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#b49bff"/><stop offset="1" stop-color="#4f6dff"/></linearGradient><linearGradient id="sk-b" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#2ee6b6"/><stop offset="1" stop-color="#1592ff"/></linearGradient><filter id="sk-s"><feGaussianBlur stdDeviation="8"/></filter></defs>' +
      '<circle cx="80" cy="80" r="64" fill="url(#sk-a)" opacity=".22" filter="url(#sk-s)"/>' +
      '<g stroke="url(#sk-a)" stroke-width="4" stroke-linecap="round"><path d="M60 26v14M80 26v14M100 26v14M60 120v14M80 120v14M100 120v14M26 60h14M26 80h14M26 100h14M120 60h14M120 80h14M120 100h14"/></g>' +
      '<rect x="40" y="40" width="80" height="80" rx="18" fill="url(#sk-a)"/>' +
      '<rect x="40" y="40" width="80" height="80" rx="18" fill="none" stroke="#fff" stroke-opacity=".35" stroke-width="2"/>' +
      '<path d="M80 56 98 63V78C98 91 90 99 80 104 70 99 62 91 62 78V63Z" fill="url(#sk-b)"/>' +
      '<path d="m71 78 6 7 12-13" fill="none" stroke="#04121a" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"/></svg>';
  }

  function emptyArt() {
    return '<svg viewBox="0 0 150 110" aria-hidden="true"><defs><linearGradient id="em-a" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#b49bff"/><stop offset="1" stop-color="#4f6dff"/></linearGradient></defs>' +
      '<ellipse cx="75" cy="96" rx="48" ry="7" fill="url(#em-a)" opacity=".18"/>' +
      '<path d="M46 40h58a18 18 0 0 1 17.6 21.7l-3.4 15.4a9 9 0 0 1-15.4 4.2L95.5 73h-41l-7.3 8.3a9 9 0 0 1-15.4-4.2l-3.4-15.4A18 18 0 0 1 46 40Z" fill="url(#em-a)"/>' +
      '<path d="M50 52v14M43 59h14" stroke="#fff" stroke-width="4" stroke-linecap="round"/><circle cx="98" cy="55" r="3.4" fill="#fff"/><circle cx="106" cy="63" r="3.4" fill="#fff"/>' +
      '<path d="M30 20l2 5 5 2-5 2-2 5-2-5-5-2 5-2zM122 14l1.5 3.5 3.5 1.5-3.5 1.5-1.5 3.5-1.5-3.5-3.5-1.5 3.5-1.5z" fill="url(#em-a)" opacity=".8"/></svg>';
  }

  function cover(id, name) {
    var h = hash(id), h1 = h % 360, h2 = (h1 + 50 + (h >> 7) % 90) % 360;
    var pid = "cv" + (h % 100000);
    var shapes = "";
    for (var i = 0; i < 7; i++) {
      var x = (h >> (i * 3)) % 300, y = (h >> (i * 2 + 1)) % 140, r = 18 + ((h >> i) % 46);
      shapes += '<circle cx="' + x + '" cy="' + y + '" r="' + r + '" fill="#fff" opacity="' + (0.05 + (i % 3) * 0.04).toFixed(2) + '"/>';
    }
    return '<div class="cover"><svg viewBox="0 0 300 132" preserveAspectRatio="xMidYMid slice" aria-hidden="true"><defs>' +
      '<linearGradient id="' + pid + '" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="hsl(' + h1 + ' 80% 58%)"/><stop offset="1" stop-color="hsl(' + h2 + ' 78% 38%)"/></linearGradient>' +
      '<pattern id="' + pid + 'p" width="14" height="14" patternUnits="userSpaceOnUse" patternTransform="rotate(35)"><path d="M0 0v14" stroke="#fff" stroke-opacity=".07" stroke-width="6"/></pattern></defs>' +
      '<rect width="300" height="132" fill="url(#' + pid + ')"/><rect width="300" height="132" fill="url(#' + pid + 'p)"/>' + shapes +
      '<path d="M0 132 L300 70 L300 132 Z" fill="#000" opacity=".18"/></svg>' +
      '<div class="cover-title">' + esc(name) + '</div></div>';
  }

  /* ------------------------------------------------------------ controls */

  function switchHtml(id, checked, disabled, labelledby) {
    return '<button class="switch" type="button" role="switch" id="' + id + '" aria-checked="' + (checked ? "true" : "false") + '"' +
      (disabled ? ' aria-disabled="true"' : "") + (labelledby ? ' aria-labelledby="' + labelledby + '"' : "") + '></button>';
  }

  function bindSwitch(id, onChange) {
    var el = document.getElementById(id);
    if (!el) return;
    el.addEventListener("click", function () {
      if (el.getAttribute("aria-disabled") === "true") return;
      var next = el.getAttribute("aria-checked") !== "true";
      el.setAttribute("aria-checked", next ? "true" : "false");
      onChange(next);
    });
  }

  function segmentedHtml(id, options, value, labelledby) {
    var html = '<div class="segmented" role="radiogroup" id="' + id + '" aria-labelledby="' + labelledby + '"><span class="thumb"></span>';
    options.forEach(function (o) {
      var on = o.value === value;
      html += '<button type="button" role="radio" data-value="' + esc(o.value) + '" aria-checked="' + on + '" tabindex="' + (on ? 0 : -1) + '">' + esc(o.label) + '</button>';
    });
    return html + "</div>";
  }

  function placeThumb(group) {
    var on = $('[aria-checked="true"]', group), thumb = $(".thumb", group);
    if (!on || !thumb) return;
    thumb.style.width = on.offsetWidth + "px";
    thumb.style.transform = "translateX(" + (on.offsetLeft - 4) + "px)";
  }

  function bindSegmented(id, onChange) {
    var group = document.getElementById(id);
    if (!group) return;
    var radios = $$('[role="radio"]', group);
    function select(btn, focus) {
      radios.forEach(function (r) { r.setAttribute("aria-checked", r === btn ? "true" : "false"); r.tabIndex = r === btn ? 0 : -1; });
      if (focus) btn.focus();
      placeThumb(group);
      onChange(btn.getAttribute("data-value"));
    }
    radios.forEach(function (r, i) {
      r.addEventListener("click", function () { select(r, false); });
      r.addEventListener("keydown", function (e) {
        var n = null;
        if (e.key === "ArrowRight" || e.key === "ArrowDown") n = radios[(i + 1) % radios.length];
        if (e.key === "ArrowLeft" || e.key === "ArrowUp") n = radios[(i - 1 + radios.length) % radios.length];
        if (e.key === "Home") n = radios[0];
        if (e.key === "End") n = radios[radios.length - 1];
        if (n) { e.preventDefault(); select(n, true); }
      });
    });
    requestAnimationFrame(function () { placeThumb(group); });
  }

  function listboxHtml(id, options, value, labelledby) {
    var current = options.filter(function (o) { return o.value === value; })[0] || options[0];
    var html = '<div class="select" id="' + id + '"><button type="button" class="select-btn" aria-haspopup="listbox" aria-expanded="false" aria-labelledby="' + labelledby + " " + id + '-value"><span id="' + id + '-value">' + esc(current.label) + '</span><svg><use href="#i-chevron"/></svg></button>' +
      '<ul class="listbox" role="listbox" tabindex="-1" aria-labelledby="' + labelledby + '" hidden>';
    options.forEach(function (o, i) {
      html += '<li class="option" role="option" id="' + id + "-o" + i + '" data-value="' + esc(o.value) + '" aria-selected="' + (o.value === current.value) + '"><span>' + esc(o.label) + '</span><svg><use href="#i-check"/></svg></li>';
    });
    return html + "</ul></div>";
  }

  function bindListbox(id, onChange) {
    var root = document.getElementById(id);
    if (!root) return;
    var btn = $(".select-btn", root), list = $(".listbox", root), opts = $$(".option", root);
    var active = Math.max(0, opts.findIndex(function (o) { return o.getAttribute("aria-selected") === "true"; }));
    var typed = "", typedAt = 0;
    function setActive(i) {
      active = (i + opts.length) % opts.length;
      opts.forEach(function (o, j) { o.classList.toggle("active", j === active); });
      list.setAttribute("aria-activedescendant", opts[active].id);
      opts[active].scrollIntoView({ block: "nearest" });
    }
    function open() {
      list.hidden = false;
      btn.setAttribute("aria-expanded", "true");
      setActive(active);
      list.focus();
      document.addEventListener("mousedown", outside, true);
    }
    function close(focusBtn) {
      list.hidden = true;
      btn.setAttribute("aria-expanded", "false");
      document.removeEventListener("mousedown", outside, true);
      if (focusBtn) btn.focus();
    }
    function outside(e) { if (!root.contains(e.target)) close(false); }
    function choose(i) {
      opts.forEach(function (o, j) { o.setAttribute("aria-selected", j === i ? "true" : "false"); });
      $("#" + id + "-value").textContent = $("span", opts[i]).textContent;
      close(true);
      onChange(opts[i].getAttribute("data-value"));
    }
    btn.addEventListener("click", function () { if (list.hidden) open(); else close(true); });
    btn.addEventListener("keydown", function (e) {
      if (e.key === "ArrowDown" || e.key === "ArrowUp" || e.key === "Enter" || e.key === " ") { e.preventDefault(); open(); }
    });
    list.addEventListener("keydown", function (e) {
      if (e.key === "ArrowDown") { e.preventDefault(); setActive(active + 1); }
      else if (e.key === "ArrowUp") { e.preventDefault(); setActive(active - 1); }
      else if (e.key === "Home") { e.preventDefault(); setActive(0); }
      else if (e.key === "End") { e.preventDefault(); setActive(opts.length - 1); }
      else if (e.key === "Enter" || e.key === " ") { e.preventDefault(); choose(active); }
      else if (e.key === "Escape" || e.key === "Tab") { if (e.key === "Escape") e.preventDefault(); close(e.key === "Escape"); }
      else if (e.key.length === 1) {
        var now = Date.now();
        typed = now - typedAt > 700 ? e.key.toLowerCase() : typed + e.key.toLowerCase();
        typedAt = now;
        var hit = opts.findIndex(function (o) { return $("span", o).textContent.toLowerCase().indexOf(typed) === 0; });
        if (hit >= 0) setActive(hit);
      }
    });
    opts.forEach(function (o, i) {
      o.addEventListener("mousemove", function () { if (active !== i) setActive(i); });
      o.addEventListener("click", function () { choose(i); });
    });
  }

  /* ------------------------------------------------------------ pages */

  function pillFor(on, ready) {
    if (on) return '<span class="pill on">' + te("tier.on") + "</span>";
    if (ready) return '<span class="pill ready">' + te("tier.ready") + "</span>";
    return '<span class="pill">' + te("tier.off") + "</span>";
  }

  function renderOverview() {
    var snap = S.snapshot, st = snap.status, state = tierState();
    var title, sub;
    if (state === "offline") { title = t("state.offline"); sub = t("state.offline.sub"); }
    else if (state === "issue") { title = t("state.issue"); sub = t("state.issue.sub"); }
    else if (state === "game") { title = t("state.game", { game: st.game.name }); sub = t("state.game.sub", { tier: st.game.tier }); }
    else { title = t("state.protected"); sub = t("state.protected.sub"); }

    var stats = "";
    if (st && st.game) {
      var g = st.game;
      stats += '<div class="stat"><div class="stat-k">' + te("overview.since") + '</div><div class="stat-v">' + esc(fmtDuration(Date.now() / 1000 - g.started_at)) + "</div></div>";
      stats += '<div class="stat"><div class="stat-k">' + te("overview.heartbeats") + '</div><div class="stat-v">' + esc(fmtNum(g.heartbeats)) + "</div></div>";
      stats += '<div class="stat"><div class="stat-k">' + te("overview.sensor") + '</div><div class="stat-v">' + (g.sensor === "armed" ? te("tier.on") : te("tier.off")) + "</div></div>";
    } else if (state !== "offline") {
      stats += '<div class="stat"><div class="stat-k">' + te("overview.session") + '</div><div class="stat-v small">' + te("overview.no_session") + "</div></div>";
    }
    if (st && st.update) {
      stats += '<div class="stat"><div class="stat-k">' + te("state.update") + '</div><div class="stat-v">' + esc(st.update.version) + "</div></div>";
    }

    var issues = "";
    if (st && st.issues && st.issues.length) {
      issues = '<div class="issue-list">' + st.issues.map(function (i) {
        var key = "issue." + i.code;
        var msg = S.strings[key] != null ? t(key) : t("issue.unknown");
        return '<div class="issue"><svg><use href="#i-pulse"/></svg><div>' + esc(msg) + (i.detail ? "<small>" + esc(i.detail) + "</small>" : "") + "</div></div>";
      }).join("") + "</div>";
    }

    var running = st && st.game;
    var t2on = !!(running && running.tier >= 2);
    var t3on = !!(running && running.sensor === "armed");
    var tiers = [
      { n: 1, on: state !== "offline", ready: false },
      { n: 2, on: t2on, ready: state !== "offline" && !running },
      { n: 3, on: t3on, ready: kernelEnabled() && !t3on }
    ].map(function (x) {
      return '<article class="card tier" data-tier="' + x.n + '"><div class="tier-top"><div class="tier-num">' + x.n + "</div>" + pillFor(x.on, x.ready) + "</div>" +
        "<h3>" + te("tier." + x.n + ".title") + "</h3><p>" + te("tier." + x.n + ".body") + "</p></article>";
    }).join("");

    $("#page-overview").innerHTML =
      '<p class="eyebrow">' + te("overview.eyebrow") + "</p>" +
      '<div class="card hero" data-state="' + state + '"><div class="hero-text"><h1 class="hero-title">' + esc(title) + '</h1><p class="hero-sub">' + esc(sub) + '</p><div class="stats">' + stats + "</div>" + issues + "</div>" +
      '<div class="hero-art">' + emblem(state) + "</div></div>" +
      '<div class="section"><h2 class="h2">' + te("overview.layers") + '</h2><div class="tiers stagger">' + tiers + "</div></div>" +
      '<div class="section explain stagger">' +
      '<article class="card">' + spotTrust() + "<h3>" + te("trust.title") + "</h3><p>" + te("trust.body") + "</p></article>" +
      '<article class="card">' + spotIntegrity() + "<h3>" + te("integrity.title") + "</h3><p>" + te("integrity.body") + "</p></article></div>";
  }

  function renderSessions() {
    var list = S.snapshot.sessions || [];
    var body;
    if (!list.length) {
      body = '<div class="card empty">' + emptyArt() + "<div>" + te("sessions.empty") + "</div></div>";
    } else {
      body = '<div class="timeline stagger">' + list.map(function (s) {
        var end = s.ended_at || Date.now() / 1000;
        var k = s.kernel;
        var blocked = k ? (k.handles_stripped + k.access_blocked + k.access_observed) : 0;
        var side = s.ended_at == null
          ? '<span class="pill live">' + te("sessions.running") + "</span>"
          : blocked > 0
            ? '<span class="pill warn">' + te("sessions.blocked") + ": " + esc(fmtNum(blocked)) + "</span>"
            : '<span class="pill on">' + te("sessions.clean") + "</span>";
        return '<article class="card row"><div class="avatar" data-grad="' + esc(gradientFor(s.game)) + '">' + esc(initials(s.name)) + "</div>" +
          '<div><div class="row-title">' + esc(s.name) + '</div><div class="row-meta"><span>' + esc(fmtDate(s.started_at)) + "</span><span>" + te("sessions.duration") + " " + esc(fmtDuration(end - s.started_at)) + "</span><span>" + te("sessions.heartbeats") + " " + esc(fmtNum(s.heartbeats)) + "</span></div></div>" +
          '<div class="row-side"><span class="pill plain">' + te("tier.label", { tier: s.tier }) + "</span>" + side + "</div></article>";
      }).join("") + "</div>";
    }
    $("#page-sessions").innerHTML = '<h1 class="h1">' + te("sessions.title") + "</h1>" + '<div class="section">' + body + "</div>";
    // Inline style attributes are blocked by the content security policy;
    // generated colors are applied through the CSSOM instead.
    $$("[data-grad]", $("#page-sessions")).forEach(function (el) { el.style.background = el.getAttribute("data-grad"); });
  }

  function renderGames() {
    var list = S.snapshot.games || [];
    var body;
    if (!list.length) {
      body = '<div class="card empty">' + emptyArt() + "<div>" + te("games.empty") + "</div></div>";
    } else {
      body = '<div class="games stagger">' + list.map(function (g) {
        var p = g.policy;
        var mode = p.kernel || "off";
        var cls = mode === "required" ? "warn" : mode === "optional" ? "ready" : "";
        return '<article class="card game">' + cover(p.id, p.name) + '<div class="game-body"><div><span class="pill ' + cls + '">' + te("games.kernel." + mode) + "</span></div>" +
          '<div class="muted">' + (g.last_played ? te("games.last_played", { when: fmtRelative(g.last_played) }) : te("games.never")) + "</div></div></article>";
      }).join("") + "</div>";
    }
    $("#page-games").innerHTML = '<h1 class="h1">' + te("games.title") + "</h1>" + '<div class="section">' + body + "</div>";
  }

  function renderPrivacy() {
    var items = S.snapshot.privacy || [];
    if (!items.length) {
      items = [
        "server.gameplay", "heartbeat.keys", "heartbeat.build_hash", "heartbeat.manifest_root", "heartbeat.code_hash", "heartbeat.clock",
        "heartbeat.debug_signals", "heartbeat.modules", "heartbeat.overlays", "kernel.counters", "kernel.process_ids", "kernel.name_hashes",
        "never.files", "never.identifiers", "never.screens"
      ].map(function (k) {
        var tier = k.indexOf("kernel.") === 0 ? 3 : k.indexOf("heartbeat.") === 0 ? 2 : 1;
        return { key: k, tier: tier, sent: k.indexOf("never.") !== 0 && k !== "kernel.process_ids" && k !== "kernel.name_hashes", active: false };
      });
    }
    var groups = [
      { cls: "g-sent", icon: "i-upload", title: "privacy.sent", rows: items.filter(function (i) { return i.sent; }) },
      { cls: "g-local", icon: "i-home", title: "privacy.local", rows: items.filter(function (i) { return !i.sent && i.key.indexOf("never.") !== 0; }) },
      { cls: "g-never", icon: "i-ban", title: "privacy.never", rows: items.filter(function (i) { return i.key.indexOf("never.") === 0; }) }
    ];
    var html = '<p class="eyebrow">' + te("nav.privacy") + '</p><h1 class="h1">' + te("privacy.title") + '</h1><p class="lead">' + te("privacy.lead") + '</p><div class="groups">';
    groups.forEach(function (g) {
      html += '<section><div class="group-head"><span class="group-icon ' + g.cls + '"><svg><use href="#' + g.icon + '"/></svg></span><h2 class="h2 flush">' + te(g.title) + '</h2></div><div class="items stagger">';
      g.rows.forEach(function (r) {
        var never = r.key.indexOf("never.") === 0;
        html += '<article class="card item"><div class="item-head"><span class="item-title">' + te("privacy." + r.key + ".title") + "</span>" +
          (never ? "" : '<span class="item-tags"><span class="tchip">' + te("tier.label", { tier: r.tier }) + '</span><span class="dot-state' + (r.active ? " active" : "") + '" title="' + te(r.active ? "privacy.active" : "privacy.inactive") + '"></span><span class="sr">' + te(r.active ? "privacy.active" : "privacy.inactive") + "</span></span>") +
          "</div><p>" + te("privacy." + r.key + ".body") + "</p></article>";
      });
      html += "</div></section>";
    });
    $("#page-privacy").innerHTML = html + "</div>";
  }

  function platformText() {
    var st = S.snapshot.status;
    var name = st ? st.kernel.sensor_name : "";
    return t("consent.platform." + S.platform, { sensor: name });
  }

  function renderKernel() {
    var st = S.snapshot.status;
    var enabled = kernelEnabled(), unsupported = kernelUnsupported();
    var status = unsupported ? '<span class="pill warn">' + te("kernel.status.unsupported") + "</span>"
      : enabled ? '<span class="pill on">' + te("kernel.status.on") + "</span>" : '<span class="pill">' + te("kernel.status.off") + "</span>";
    var meta = "";
    if (st) {
      meta += "<div><b>" + te("kernel.sensor_name") + ":</b> " + esc(st.kernel.sensor_name) + "</div>";
      if (enabled && st.kernel.consent.accepted_at) meta += "<div>" + te("kernel.accepted_on", { when: fmtDate(st.kernel.consent.accepted_at) }) + "</div>";
      var av = st.kernel.availability;
      if (av && av.detail) meta += '<div class="mono-small">' + esc(av.detail) + "</div>";
    }
    meta += "<div>" + esc(platformText()) + "</div>";
    var action = enabled
      ? '<button type="button" class="btn btn-danger" id="k-disable"><svg><use href="#i-x"/></svg>' + te("kernel.disable") + "</button>"
      : '<button type="button" class="btn btn-primary" id="k-enable"' + (unsupported || !S.snapshot.connected ? ' aria-disabled="true"' : "") + '><svg><use href="#i-lock"/></svg>' + te("kernel.enable") + "</button>";
    $("#page-kernel").innerHTML =
      '<p class="eyebrow">' + te("tier.label", { tier: 3 }) + '</p><h1 class="h1">' + te("kernel.title") + '</h1><p class="lead">' + te("kernel.lead") + "</p>" +
      '<div class="card kernel-hero"><div><div>' + status + '</div><div class="kernel-meta">' + meta + '</div><div class="actions">' + action + "</div></div>" + spotKernel() + "</div>" +
      '<div class="section honest"><b>' + te("consent.limits.title") + "</b>" + te("consent.limits.body") + "</div>";
    var en = $("#k-enable");
    if (en) en.addEventListener("click", function () { if (en.getAttribute("aria-disabled") !== "true") openConsent(en); });
    var dis = $("#k-disable");
    if (dis) dis.addEventListener("click", function () { post({ cmd: "consent", accept: false }); });
  }

  function renderSettings() {
    var st = S.snapshot.status;
    var langOpts = S.langs.map(function (l) { return { value: l.code, label: l.name }; });
    var themeOpts = ["system", "dark", "light"].map(function (v) { return { value: v, label: t("settings.theme." + v) }; });
    var updText = st && st.update ? t("settings.updates.available", { version: st.update.version }) : t("settings.updates.none");
    $("#page-settings").innerHTML =
      '<h1 class="h1">' + te("settings.title") + '</h1><div class="section settings stagger">' +
      '<div class="card setting"><div><h3 id="lbl-lang">' + te("settings.language") + "</h3></div>" + listboxHtml("sel-lang", langOpts, S.lang, "lbl-lang") + "</div>" +
      '<div class="card setting"><div><h3 id="lbl-theme">' + te("settings.theme") + "</h3></div>" + segmentedHtml("seg-theme", themeOpts, S.settings.theme, "lbl-theme") + "</div>" +
      '<div class="card setting"><div><h3 id="lbl-auto">' + te("settings.autostart") + "</h3><p>" + te("settings.autostart.body") + "</p></div>" + switchHtml("sw-auto", S.settings.autostart, false, "lbl-auto") + "</div>" +
      '<div class="card setting"><div><h3 id="lbl-pause">' + te("settings.pause_idle") + "</h3><p>" + te("settings.pause_idle.body") + "</p></div>" + switchHtml("sw-pause", st ? st.pause_when_idle : true, !S.snapshot.connected, "lbl-pause") + "</div>" +
      '<div class="card setting"><div><h3>' + te("settings.updates") + "</h3><p>" + esc(updText) + '</p></div><button type="button" class="btn btn-ghost" id="btn-upd"' + (S.snapshot.connected ? "" : ' aria-disabled="true"') + ">" + te("settings.updates.check") + "</button></div>" +
      '<p class="lead about">' + te("settings.about") + (st ? " " + esc(st.agent) : "") + "</p></div>";
    bindListbox("sel-lang", function (v) { post({ cmd: "set_lang", value: v }); });
    bindSegmented("seg-theme", function (v) { S.settings.theme = v; applyTheme(); post({ cmd: "set_theme", value: v }); });
    bindSwitch("sw-auto", function (v) { post({ cmd: "set_autostart", value: v }); });
    bindSwitch("sw-pause", function (v) { post({ cmd: "set_pause", value: v }); });
    var upd = $("#btn-upd");
    upd.addEventListener("click", function () { if (upd.getAttribute("aria-disabled") !== "true") post({ cmd: "check_updates" }); });
  }

  function renderLogs() {
    var logs = S.snapshot.logs || [];
    var body = logs.length
      ? '<div class="card logs" tabindex="0">' + logs.map(function (l) {
        var d = new Date(l.time_ms);
        var time = ("0" + d.getHours()).slice(-2) + ":" + ("0" + d.getMinutes()).slice(-2) + ":" + ("0" + d.getSeconds()).slice(-2);
        return '<div class="log"><span class="log-t">' + time + '</span><span class="log-l ' + esc(l.level) + '">' + esc(l.level) + "</span><span>" + esc(l.message) + "</span></div>";
      }).join("") + "</div>"
      : '<div class="card empty">' + te("logs.empty") + "</div>";
    $("#page-logs").innerHTML = '<div class="logbar"><h1 class="h1 flush">' + te("logs.title") + '</h1><button type="button" class="btn btn-ghost" id="btn-copy"><svg><use href="#i-copy"/></svg><span>' + te("logs.copy") + "</span></button></div>" + body;
    var box = $(".logs");
    if (box) box.scrollTop = box.scrollHeight;
    $("#btn-copy").addEventListener("click", function () {
      var text = logs.map(function (l) { return new Date(l.time_ms).toISOString() + " " + l.level + " " + l.message; }).join("\n");
      var done = function () { toast(t("logs.copied"), false); };
      if (navigator.clipboard && navigator.clipboard.writeText) navigator.clipboard.writeText(text).then(done, function () { fallbackCopy(text); done(); });
      else { fallbackCopy(text); done(); }
    });
  }

  function fallbackCopy(text) {
    var ta = document.createElement("textarea");
    ta.value = text;
    ta.setAttribute("readonly", "");
    ta.style.position = "fixed";
    ta.style.opacity = "0";
    document.body.appendChild(ta);
    ta.select();
    try { document.execCommand("copy"); } catch (e) { /* ignored */ }
    document.body.removeChild(ta);
  }

  /* ------------------------------------------------------------ consent dialog */

  var lastFocus = null;
  function openConsent(from) {
    lastFocus = from || document.activeElement;
    S.consentOpen = true;
    S.consentChecked = false;
    var root = $("#modal-root"), box = $("#consent");
    var li = function (keys) { return keys.map(function (k) { return "<li>" + te(k) + "</li>"; }).join(""); };
    box.innerHTML =
      '<div class="modal-head"><p class="eyebrow">' + te("tier.label", { tier: 3 }) + '</p><h2 class="h1" id="consent-title">' + te("consent.title") + '</h2><p class="lead flush">' + te("consent.intro") + "</p></div>" +
      '<div class="modal-body"><div class="cols">' +
      '<div class="list-card does"><h3><svg><use href="#i-check"/></svg>' + te("consent.does.title") + "</h3><ul>" + li(["consent.does.1", "consent.does.2", "consent.does.3", "consent.does.4"]) + "</ul></div>" +
      '<div class="list-card not"><h3><svg><use href="#i-x"/></svg>' + te("consent.not.title") + "</h3><ul>" + li(["consent.not.1", "consent.not.2", "consent.not.3", "consent.not.4"]) + "</ul></div></div>" +
      '<div class="honest"><b>' + te("consent.limits.title") + "</b>" + te("consent.limits.body") + "</div>" +
      '<p class="lead flush">' + esc(platformText()) + " " + te("consent.remove") + "</p>" +
      '<button type="button" class="check" role="checkbox" aria-checked="false" id="consent-check"><span class="check-box"><svg viewBox="0 0 24 24"><path d="m5.5 12.5 4.2 4.2 8.8-9.4"/></svg></span><span>' + te("consent.confirm") + "</span></button></div>" +
      '<div class="modal-foot"><button type="button" class="btn btn-ghost" id="consent-no">' + te("consent.decline") + '</button><button type="button" class="btn btn-primary" id="consent-yes" aria-disabled="true">' + te("consent.accept") + "</button></div>";
    root.hidden = false;
    var check = $("#consent-check"), yes = $("#consent-yes");
    check.addEventListener("click", function () {
      S.consentChecked = !S.consentChecked;
      check.setAttribute("aria-checked", S.consentChecked ? "true" : "false");
      yes.setAttribute("aria-disabled", S.consentChecked ? "false" : "true");
    });
    yes.addEventListener("click", function () {
      if (!S.consentChecked) return;
      post({ cmd: "consent", accept: true });
      closeConsent();
    });
    $("#consent-no").addEventListener("click", closeConsent);
    $("#consent-title").setAttribute("tabindex", "-1");
    $("#consent-title").focus();
  }

  function closeConsent() {
    S.consentOpen = false;
    $("#modal-root").hidden = true;
    $("#consent").innerHTML = "";
    if (lastFocus && document.body.contains(lastFocus)) lastFocus.focus();
    else { var k = $("#k-enable") || $("#k-disable"); if (k) k.focus(); }
  }

  document.addEventListener("keydown", function (e) {
    if (!S.consentOpen) return;
    if (e.key === "Escape") { e.preventDefault(); closeConsent(); return; }
    if (e.key !== "Tab") return;
    var f = $$("#consent button");
    if (!f.length) return;
    var first = f[0], last = f[f.length - 1];
    if (e.shiftKey && (document.activeElement === first || !$("#consent").contains(document.activeElement))) { e.preventDefault(); last.focus(); }
    else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); }
  });
  $("#modal-root").addEventListener("click", function (e) { if (e.target.hasAttribute("data-close-modal")) closeConsent(); });

  /* ------------------------------------------------------------ toasts */

  function toast(text, err) {
    var el = document.createElement("div");
    el.className = "toast" + (err ? " err" : "");
    el.textContent = text;
    $("#toasts").appendChild(el);
    setTimeout(function () { el.remove(); }, 4200);
  }

  /* ------------------------------------------------------------ navigation */

  var renderers = {
    overview: renderOverview, sessions: renderSessions, games: renderGames, privacy: renderPrivacy,
    kernel: renderKernel, settings: renderSettings, logs: renderLogs
  };

  function go(page, focusTab) {
    if (PAGES.indexOf(page) < 0) page = "overview";
    var changed = page !== S.page;
    S.page = page;
    PAGES.forEach(function (p) {
      var tab = $("#tab-" + p), panel = $("#page-" + p);
      var on = p === page;
      tab.setAttribute("aria-selected", on ? "true" : "false");
      tab.tabIndex = on ? 0 : -1;
      panel.hidden = !on;
    });
    if (changed) $("#content").scrollTop = 0;
    renderers[page]();
    if (focusTab) $("#tab-" + page).focus();
  }

  $$(".nav-item").forEach(function (tab, i, all) {
    tab.addEventListener("click", function () { go(tab.getAttribute("data-page"), false); });
    tab.addEventListener("keydown", function (e) {
      var n = null;
      if (e.key === "ArrowDown") n = all[(i + 1) % all.length];
      if (e.key === "ArrowUp") n = all[(i - 1 + all.length) % all.length];
      if (e.key === "Home") n = all[0];
      if (e.key === "End") n = all[all.length - 1];
      if (n) { e.preventDefault(); go(n.getAttribute("data-page"), true); }
    });
  });

  function applyStatic() {
    document.documentElement.lang = S.lang;
    document.documentElement.setAttribute("data-platform", S.platform);
    $$("[data-i18n]").forEach(function (el) { el.textContent = t(el.getAttribute("data-i18n")); });
    $$("[data-i18n-label]").forEach(function (el) { el.setAttribute("aria-label", t(el.getAttribute("data-i18n-label"))); });
    var c = $("#conn"), st = S.snapshot.status;
    c.classList.toggle("on", !!S.snapshot.connected);
    $("#conn-text").textContent = S.snapshot.connected && st ? st.agent : t("state.offline");
    var badge = $("#tab-kernel .badge-dot");
    var hasIssue = !!(st && st.issues && st.issues.length);
    if (hasIssue && !badge) { var d = document.createElement("span"); d.className = "badge-dot"; $("#tab-kernel").appendChild(d); }
    if (!hasIssue && badge) badge.remove();
  }

  function renderAll() {
    applyTheme();
    applyStatic();
    // Re-render only the visible page; keep focus inside it when possible.
    var focusedId = document.activeElement && document.activeElement.id;
    var open = $(".listbox:not([hidden])");
    if (open) return; // do not rebuild a dropdown under the pointer
    renderers[S.page]();
    if (focusedId && document.getElementById(focusedId)) document.getElementById(focusedId).focus();
  }

  /* ------------------------------------------------------------ chrome */

  $$("[data-drag]").forEach(function (el) {
    el.addEventListener("mousedown", function (e) { if (e.button === 0) post({ cmd: "drag" }); });
  });
  $("#btn-min").addEventListener("click", function () { post({ cmd: "minimize" }); });
  $("#btn-close").addEventListener("click", function () { post({ cmd: "close" }); });

  /* ------------------------------------------------------------ bridge */

  window.valkyr = {
    receive: function (msg) {
      if (!msg || typeof msg !== "object") return;
      if (msg.type === "navigate") { go(msg.page, false); return; }
      if (msg.type !== "state") return;
      if (msg.strings) S.strings = msg.strings;
      S.lang = msg.lang || S.lang;
      S.platform = msg.platform || S.platform;
      S.settings = msg.settings || S.settings;
      S.langs = msg.langs || S.langs;
      var snap = msg.snapshot || S.snapshot;
      if (snap.answers !== S.seenAnswers) {
        if (snap.last_error && S.seenAnswers !== 0) {
          var key = "issue." + snap.last_error;
          toast(S.strings[key] != null ? t(key) : t("issue.unknown"), true);
        } else if (S.seenAnswers !== 0 && S.page === "kernel" && !snap.last_error && kernelEnabled() && !(snap.status && snap.status.kernel.consent.kernel_opt_in)) {
          toast(t("kernel.removed"), false);
        }
        S.seenAnswers = snap.answers;
      }
      S.snapshot = snap;
      renderAll();
    }
  };

  applyTheme();
  go("overview", false);
  post({ cmd: "ready" });
  // Keep durations ticking while a game runs.
  setInterval(function () { if (S.page === "overview" && S.snapshot.status && S.snapshot.status.game) renderOverview(); }, 15000);
})();
