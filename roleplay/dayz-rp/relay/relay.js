#!/usr/bin/env node
'use strict';
// DayZ's RestApi cannot set an Authorization header, so the server mod posts to this local relay.
// It adds the bearer key and the Valkyr-Signature header and forwards to the Valkyr server.
// Usage: VALKYR_URL=http://127.0.0.1:7420 VALKYR_KEY=... [VALKYR_SECRET=...] [PORT=7421] node relay.js
// Only requests below /v1/ are forwarded and the relay listens on 127.0.0.1 only.
const http = require('http');
const { URL } = require('url');
const { signHeader } = require('./valkyr.js');

const target = new URL(process.env.VALKYR_URL || 'http://127.0.0.1:7420');
const key = process.env.VALKYR_KEY || '';
const secret = process.env.VALKYR_SECRET || '';
const port = Number(process.env.PORT || 7421);

function relay(req, res, body) {
  if (!req.url.startsWith('/v1/')) { res.writeHead(404); return res.end(); }
  const headers = { Authorization: 'Bearer ' + key, 'Content-Type': 'application/json' };
  if (body.length && secret) headers['Valkyr-Signature'] = signHeader(secret, Date.now(), body);
  const up = http.request({ host: target.hostname, port: target.port || 80, path: req.url, method: req.method, headers, timeout: 5000 }, (r) => {
    res.writeHead(r.statusCode, { 'Content-Type': 'application/json' });
    r.pipe(res);
  });
  up.on('error', () => { res.writeHead(502); res.end(); });
  up.on('timeout', () => up.destroy());
  up.end(body);
}

if (require.main === module) {
  http.createServer((req, res) => {
    const chunks = [];
    req.on('data', (c) => chunks.push(c));
    req.on('end', () => relay(req, res, Buffer.concat(chunks)));
  }).listen(port, '127.0.0.1', () => console.log(`valkyr relay on 127.0.0.1:${port} -> ${target.href}`));
}
module.exports = { relay };
