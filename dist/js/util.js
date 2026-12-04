/* Shared helpers: seeded randomness, formatting and translation.
   Loaded first; everything hangs off window.VK. */
(function () {
  'use strict';
  var VK = (window.VK = window.VK || {});

  // Deterministic generator (mulberry32) so demo data and screenshots are stable.
  VK.rng = function (seed) {
    var a = seed >>> 0;
    var r = function () {
      a = (a + 0x6d2b79f5) >>> 0;
      var t = a;
      t = Math.imul(t ^ (t >>> 15), t | 1);
      t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
    r.int = function (lo, hi) { return lo + Math.floor(r() * (hi - lo + 1)); };
    r.pick = function (list) { return list[Math.floor(r() * list.length)]; };
    r.range = function (lo, hi) { return lo + r() * (hi - lo); };
    r.normal = function (mu, sd) {
      var u = 1 - r();
      var v = r();
      return mu + sd * Math.sqrt(-2 * Math.log(u)) * Math.cos(2 * Math.PI * v);
    };
    r.chance = function (p) { return r() < p; };
    return r;
  };

  VK.clamp = function (x, lo, hi) { return Math.max(lo, Math.min(hi, x)); };
  VK.lerp = function (a, b, t) { return a + (b - a) * t; };

  VK.esc = function (s) {
    return String(s == null ? '' : s).replace(/[&<>"']/g, function (c) {
      return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c];
    });
  };

  // Translation. Reads the reactive store so every { t(...) } re-renders
  // when the language changes.
  VK.lang = function () {
    var s = window.V && window.V.stores && window.V.stores.app;
    return (s && s.lang) || 'en';
  };
  VK.t = function (key, params) {
    var table = (window.VK_STRINGS || {})[VK.lang()] || {};
    var en = (window.VK_STRINGS || {}).en || {};
    var s = table[key];
    if (s === undefined) s = en[key];
    if (s === undefined) return key;
    if (params) {
      s = s.replace(/\{(\w+)\}/g, function (m, k) { return params[k] === undefined ? m : params[k]; });
    }
    return s;
  };
  VK.has = function (key) {
    var en = (window.VK_STRINGS || {}).en || {};
    return key in en;
  };

  var LOCALES = { en: 'en-US', pt: 'pt-BR', es: 'es-ES', ja: 'ja-JP' };
  VK.locale = function () { return LOCALES[VK.lang()] || 'en-US'; };

  VK.num = function (x, digits) {
    if (x === null || x === undefined || isNaN(x)) return '-';
    return new Intl.NumberFormat(VK.locale(), { maximumFractionDigits: digits === undefined ? 0 : digits, minimumFractionDigits: digits || 0 }).format(x);
  };
  VK.compact = function (x) {
    if (x === null || x === undefined || isNaN(x)) return '-';
    return new Intl.NumberFormat(VK.locale(), { notation: 'compact', maximumFractionDigits: 1 }).format(x);
  };
  VK.pct = function (p, digits) {
    if (p === null || p === undefined || isNaN(p)) return '-';
    return new Intl.NumberFormat(VK.locale(), { style: 'percent', maximumFractionDigits: digits === undefined ? 1 : digits, minimumFractionDigits: digits === undefined ? 1 : digits }).format(p);
  };
  // A small probability as a percent with enough digits to be meaningful.
  VK.smallPct = function (p) {
    if (p <= 0) return VK.pct(0, 0);
    if (p >= 0.1) return VK.pct(p, 0);
    if (p >= 0.01) return VK.pct(p, 1);
    if (p >= 0.001) return VK.pct(p, 2);
    return VK.pct(p, 3);
  };
  VK.oneIn = function (p) {
    if (p <= 0) return '-';
    return VK.compact(Math.round(1 / p));
  };
  VK.ms = function (x) {
    if (x < 1) return VK.num(x * 1000, 0) + ' us';
    if (x < 1000) return VK.num(x, x < 10 ? 1 : 0) + ' ms';
    return VK.num(x / 1000, 1) + ' s';
  };
  VK.date = function (ms, withTime) {
    var o = withTime === false ? { dateStyle: 'medium' } : { dateStyle: 'medium', timeStyle: 'short' };
    return new Intl.DateTimeFormat(VK.locale(), o).format(new Date(ms));
  };
  VK.time = function (ms) {
    return new Intl.DateTimeFormat(VK.locale(), { hour: '2-digit', minute: '2-digit', second: '2-digit', hour12: false }).format(new Date(ms));
  };
  VK.hhmm = function (ms) {
    return new Intl.DateTimeFormat(VK.locale(), { hour: '2-digit', minute: '2-digit', hour12: false }).format(new Date(ms));
  };
  VK.ago = function (ms, now) {
    var d = Math.round(((now || Date.now()) - ms) / 1000);
    var rtf = new Intl.RelativeTimeFormat(VK.locale(), { numeric: 'auto', style: 'short' });
    if (Math.abs(d) < 45) return rtf.format(-d, 'second');
    if (Math.abs(d) < 3600) return rtf.format(-Math.round(d / 60), 'minute');
    if (Math.abs(d) < 86400) return rtf.format(-Math.round(d / 3600), 'hour');
    return rtf.format(-Math.round(d / 86400), 'day');
  };
  VK.dur = function (ms) {
    var s = Math.max(0, Math.round(ms / 1000));
    var m = Math.floor(s / 60);
    return m + ':' + String(s % 60).padStart(2, '0');
  };
  VK.initials = function (name) {
    var parts = String(name || '?').replace(/[^A-Za-z0-9 _]/g, ' ').split(/[ _]+|(?=[A-Z][a-z])/).filter(Boolean);
    return ((parts[0] || '?')[0] + ((parts[1] || '')[0] || (parts[0] || '')[1] || '')).toUpperCase();
  };
  VK.hue = function (id) { return (Number(String(id).slice(-6)) * 47) % 360; };
  VK.mask = function (s, keep) {
    s = String(s || '');
    keep = keep || 4;
    if (s.length <= keep) return s;
    return s.slice(0, keep) + '****' + s.slice(-2);
  };

  // Action ladder of valkyr_core::Action, weakest first.
  VK.ACTIONS = ['none', 'log', 'review', 'shadow_queue', 'kick', 'restrict', 'ban'];
  VK.actionRank = function (a) { return VK.ACTIONS.indexOf(a); };

  // Trust (0..100) bands used across the app.
  VK.trustBand = function (t) {
    if (t >= 80) return 'green';
    if (t >= 50) return 'gold';
    if (t >= 20) return 'orange';
    return 'red';
  };
  VK.colorVar = function (band) {
    return { green: 'var(--vk-green)', gold: 'var(--vk-gold)', orange: 'var(--vk-orange)', red: 'var(--vk-red)', cyan: 'var(--vk-cyan)', violet: 'var(--vk-violet)', blue: 'var(--vk-blue)' }[band] || 'var(--vk-ink3)';
  };

  VK.reducedMotion = function () {
    return document.documentElement.classList.contains('vk-still') ||
      (window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches);
  };

  VK.store = {
    get: function (k, fallback) { try { var v = window.localStorage.getItem(k); return v === null ? fallback : v; } catch (e) { return fallback; } },
    set: function (k, v) { try { if (v === null || v === undefined) window.localStorage.removeItem(k); else window.localStorage.setItem(k, v); } catch (e) { /* storage off */ } },
    sget: function (k, fallback) { try { var v = window.sessionStorage.getItem(k); return v === null ? fallback : v; } catch (e) { return fallback; } },
    sset: function (k, v) { try { if (v === null || v === undefined) window.sessionStorage.removeItem(k); else window.sessionStorage.setItem(k, v); } catch (e) { /* storage off */ } }
  };
})();
