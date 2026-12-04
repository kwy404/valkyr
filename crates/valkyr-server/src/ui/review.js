
(function () {
  'use strict';
  var KEY_SLOT = 'valkyr.review.key';
  var JUROR_SLOT = 'valkyr.review.juror';
  var THEME_SLOT = 'valkyr.review.theme';

  function load(slot) {
    try { return window.sessionStorage.getItem(slot) || ''; } catch (e) { return ''; }
  }
  function save(slot, value) {
    try {
      if (value) { window.sessionStorage.setItem(slot, value); } else { window.sessionStorage.removeItem(slot); }
    } catch (e) { /* storage disabled: keep the value in memory only */ }
  }
  function savedTheme() {
    try { return window.localStorage.getItem(THEME_SLOT) || 'dark'; } catch (e) { return 'dark'; }
  }

  var definition = {
    key: load(KEY_SLOT),
    juror: load(JUROR_SLOT),
    connected: false,
    loading: false,
    error: '',
    notice: '',
    cases: [],
    detail: null,
    choice: '',
    theme: savedTheme(),
    options: [
      { value: 'cheating', label: 'Cheating', hint: 'The evidence shows an unfair advantage.' },
      { value: 'clean', label: 'Clean', hint: 'The evidence is explained by legitimate play.' },
      { value: 'unsure', label: 'Unsure', hint: 'The evidence is not enough to tell.' }
    ],

    jurorQuery: function () {
      var j = String(this.juror || '').trim();
      return /^[0-9]+$/.test(j) ? '?juror=' + j : '';
    },

    call: function (method, path, body) {
      var self = this;
      var headers = { 'Authorization': 'Bearer ' + String(this.key || '').trim() };
      if (body !== undefined) { headers['Content-Type'] = 'application/json'; }
      return window.fetch(path, {
        method: method,
        headers: headers,
        body: body === undefined ? undefined : JSON.stringify(body),
        credentials: 'omit',
        cache: 'no-store'
      }).then(function (res) {
        if (res.status === 204) { return null; }
        return res.json().catch(function () { return null; }).then(function (data) {
          if (!res.ok) {
            var msg = data && data.error ? data.error.message + ' (' + data.error.code + ')' : 'HTTP ' + res.status;
            if (res.status === 401) { self.connected = false; }
            throw new Error(msg);
          }
          return data;
        });
      });
    },

    connect: function () {
      var self = this;
      self.error = '';
      if (!String(self.key || '').trim()) { self.error = 'Paste your review key first.'; return; }
      self.loading = true;
      return self.call('GET', '/v1/review/cases' + self.jurorQuery()).then(function (data) {
        save(KEY_SLOT, String(self.key).trim());
        save(JUROR_SLOT, String(self.juror || '').trim());
        self.cases = data.cases;
        self.connected = true;
        self.notice = data.cases.length + ' case(s) assigned';
      }).catch(function (e) { self.error = e.message; }).then(function () { self.loading = false; });
    },

    refresh: function () {
      var self = this;
      return self.call('GET', '/v1/review/cases' + self.jurorQuery()).then(function (data) {
        self.cases = data.cases;
        self.notice = 'Case list refreshed';
      }).catch(function (e) { self.error = e.message; });
    },

    open: function (id) {
      var self = this;
      self.error = '';
      self.choice = '';
      return self.call('GET', '/v1/review/cases/' + id + self.jurorQuery()).then(function (data) {
        self.detail = data;
        self.notice = 'Case ' + id + ' loaded';
        var h = document.getElementById('detail-title');
        if (h) { h.focus(); }
      }).catch(function (e) { self.error = e.message; });
    },

    flags: function () {
      if (!this.detail) { return []; }
      return this.detail.evidence.flags.slice().reverse().slice(0, 200);
    },

    pick: function (value) { this.choice = value; },

    tabFor: function (value) {
      var current = this.choice || 'cheating';
      return value === current ? '0' : '-1';
    },

    radioKey: function (event, value) {
      var order = ['cheating', 'clean', 'unsure'];
      var i = order.indexOf(value);
      var next = null;
      if (event.key === 'ArrowRight' || event.key === 'ArrowDown') { next = order[(i + 1) % order.length]; }
      if (event.key === 'ArrowLeft' || event.key === 'ArrowUp') { next = order[(i + order.length - 1) % order.length]; }
      if (event.key === 'Home') { next = order[0]; }
      if (event.key === 'End') { next = order[order.length - 1]; }
      if (event.key === ' ' || event.key === 'Enter') { event.preventDefault(); this.choice = value; return; }
      if (next) {
        event.preventDefault();
        this.choice = next;
        var el = document.getElementById('vk-opt-' + next);
        if (el) { el.focus(); }
      }
    },

    vote: function () {
      var self = this;
      if (!self.detail || !self.choice) { return; }
      var id = self.detail.case.id;
      var body = { choice: self.choice };
      var j = String(self.juror || '').trim();
      if (/^[0-9]+$/.test(j)) { body.juror = Number(j); }
      self.loading = true;
      return self.call('POST', '/v1/review/cases/' + id + '/votes', body).then(function () {
        self.notice = 'Vote recorded for case ' + id;
        self.choice = '';
        return self.refresh();
      }).catch(function (e) { self.error = e.message; }).then(function () { self.loading = false; });
    },

    signOut: function () {
      save(KEY_SLOT, '');
      save(JUROR_SLOT, '');
      this.key = '';
      this.juror = '';
      this.cases = [];
      this.detail = null;
      this.connected = false;
      this.notice = 'Signed out';
    },

    toggleTheme: function () {
      this.theme = this.theme === 'dark' ? 'light' : 'dark';
      document.documentElement.setAttribute('data-theme', this.theme);
      try { window.localStorage.setItem(THEME_SLOT, this.theme); } catch (e) { /* ignore */ }
    },

    pct: function (p) { return (Math.round(Number(p || 0) * 1000) / 10).toFixed(1) + '%'; },
    num: function (x, digits) { return x === null || x === undefined ? '-' : Number(x).toFixed(digits); },
    when: function (ms) { return new Date(Number(ms)).toLocaleString(); }
  };

  document.documentElement.setAttribute('data-theme', definition.theme);
  document.addEventListener('DOMContentLoaded', function () {
    if (!window.V) { return; }
    var jury = window.V.store('jury', definition);
    if (jury.key) { jury.connect(); }
  });
})();
