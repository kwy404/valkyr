/* Live mode: talks to valkyr-server's HTTP API v1 with a bearer key.
   Endpoints that exist today are used as documented in docs/openapi.json.
   Endpoints the dashboard needs but the server does not expose yet are
   listed in API-NEEDS.md; calling them raises a "missing" error that the
   screens show as a notice instead of failing. */
(function () {
  'use strict';
  var VK = window.VK;

  function ApiError(status, code, message, path) {
    this.status = status;
    this.code = code;
    this.message = message;
    this.path = path;
    this.missing = status === 404 && code === 'not_found';
  }

  function Api(base, key) {
    this.base = String(base || '').replace(/\/+$/, '');
    this.key = String(key || '').trim();
  }

  Api.prototype.call = function (method, path, body, opts) {
    var self = this;
    var headers = { Authorization: 'Bearer ' + this.key, Accept: 'application/json' };
    if (body !== undefined) headers['Content-Type'] = 'application/json';
    return window.fetch(this.base + path, {
      method: method,
      headers: headers,
      body: body === undefined ? undefined : JSON.stringify(body),
      credentials: 'omit',
      cache: 'no-store'
    }).then(function (res) {
      if (res.status === 204) return null;
      if (opts && opts.text) return res.ok ? res.text() : Promise.reject(new ApiError(res.status, 'http_' + res.status, 'HTTP ' + res.status, path));
      return res.json().catch(function () { return null; }).then(function (data) {
        if (!res.ok) {
          var e = data && data.error ? data.error : { code: 'http_' + res.status, message: 'HTTP ' + res.status };
          throw new ApiError(res.status, e.code, e.message, path);
        }
        return data;
      });
    }, function () {
      throw new ApiError(0, 'network', 'valkyr-server is not reachable at ' + (self.base || window.location.origin), path);
    });
  };

  // Endpoints that exist in valkyr-server today.
  Api.prototype.health = function () { return this.call('GET', '/v1/health'); };
  Api.prototype.metrics = function () { return this.call('GET', '/metrics', undefined, { text: true }); };
  Api.prototype.actions = function (since, limit) { return this.call('GET', '/v1/actions?since=' + (since || 0) + '&limit=' + (limit || 100)); };
  Api.prototype.trust = function (id) { return this.call('GET', '/v1/players/' + id + '/trust'); };
  Api.prototype.verdicts = function (id, limit) { return this.call('GET', '/v1/players/' + id + '/verdicts?limit=' + (limit || 50)); };
  Api.prototype.evidence = function (id) { return this.call('GET', '/v1/players/' + id + '/evidence'); };
  Api.prototype.clear = function (id) { return this.call('POST', '/v1/players/' + id + '/clear'); };
  Api.prototype.cases = function (juror) { return this.call('GET', '/v1/review/cases' + (juror ? '?juror=' + juror : '')); };
  Api.prototype.caseDetail = function (id, juror) { return this.call('GET', '/v1/review/cases/' + id + (juror ? '?juror=' + juror : '')); };
  Api.prototype.vote = function (id, choice, juror) { return this.call('POST', '/v1/review/cases/' + id + '/votes', juror ? { juror: Number(juror), choice: choice } : { choice: choice }); };
  Api.prototype.closeCase = function (id) { return this.call('POST', '/v1/review/cases/' + id + '/close'); };
  Api.prototype.openCase = function (player) { return this.call('POST', '/v1/review/cases', { player: Number(player) }); };
  Api.prototype.collusion = function () { return this.call('GET', '/v1/review/collusion'); };
  Api.prototype.audit = function (limit) { return this.call('GET', '/v1/audit?limit=' + (limit || 200)); };

  // Endpoints proposed in API-NEEDS.md.
  Api.prototype.need = function (method, path, body) { return this.call(method, path, body); };

  // Server sent events (proposed GET /v1/stream). Falls back to polling.
  Api.prototype.stream = function (handlers) {
    if (!window.EventSource) return null;
    // EventSource cannot send headers, so the proposal takes a short lived
    // stream token from POST /v1/stream/token (see API-NEEDS.md).
    var self = this;
    var es = null;
    this.call('POST', '/v1/stream/token').then(function (tok) {
      es = new window.EventSource(self.base + '/v1/stream?token=' + encodeURIComponent(tok.token));
      ['verdict', 'action', 'match', 'review'].forEach(function (k) {
        es.addEventListener(k, function (e) { try { if (handlers[k]) handlers[k](JSON.parse(e.data)); } catch (err) { /* bad event */ } });
      });
      es.onerror = function () { if (handlers.error) handlers.error(); };
    }).catch(function (e) { if (handlers.error) handlers.error(e); });
    return { close: function () { if (es) es.close(); } };
  };

  // Prometheus text format to { name: [{ labels, value }] }.
  VK.parseMetrics = function (text) {
    var out = {};
    String(text || '').split('\n').forEach(function (line) {
      if (!line || line[0] === '#') return;
      var m = line.match(/^([a-zA-Z_:][\w:]*)(\{([^}]*)\})?\s+(\S+)/);
      if (!m) return;
      var labels = {};
      if (m[3]) m[3].replace(/(\w+)="((?:[^"\\]|\\.)*)"/g, function (s, k, v) { labels[k] = v.replace(/\\(.)/g, '$1'); return s; });
      (out[m[1]] = out[m[1]] || []).push({ labels: labels, value: Number(m[4]) });
    });
    return out;
  };

  // Quantile from cumulative histogram buckets.
  VK.histQuantile = function (buckets, q) {
    var list = (buckets || []).map(function (b) { return { le: b.labels.le === '+Inf' ? Infinity : Number(b.labels.le), c: b.value }; }).sort(function (a, b) { return a.le - b.le; });
    var total = list.length ? list[list.length - 1].c : 0;
    if (!total) return 0;
    var target = total * q;
    var prevLe = 0;
    var prevC = 0;
    for (var i = 0; i < list.length; i++) {
      if (list[i].c >= target) {
        if (list[i].le === Infinity) return prevLe;
        var span = list[i].c - prevC || 1;
        return prevLe + (list[i].le - prevLe) * ((target - prevC) / span);
      }
      prevLe = list[i].le;
      prevC = list[i].c;
    }
    return prevLe;
  };

  VK.Api = Api;
  VK.ApiError = ApiError;
})();
