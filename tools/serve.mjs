// Static file server for the built dashboard (dist/) with no dependencies.
//
//   node tools/serve.mjs [--port 7431] [--dir dist] [--api http://127.0.0.1:7420]
//
// With --api, requests under /v1/ and /metrics are forwarded to a running
// valkyr-server so the live mode works without CORS during development.

import { createServer, request as httpRequest } from 'node:http';
import { readFile, stat } from 'node:fs/promises';
import { extname, join, normalize, resolve } from 'node:path';

const args = process.argv.slice(2);
const opt = (name, fallback) => {
  const i = args.indexOf('--' + name);
  return i >= 0 && args[i + 1] ? args[i + 1] : fallback;
};
const port = Number(opt('port', process.env.PORT || 7431));
const root = resolve(opt('dir', 'dist'));
const api = opt('api', '');

const TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.ico': 'image/x-icon',
  '.woff2': 'font/woff2',
};

function proxy(req, res) {
  const target = new URL(req.url, api);
  const up = httpRequest(target, { method: req.method, headers: { ...req.headers, host: target.host } }, (r) => {
    res.writeHead(r.statusCode || 502, r.headers);
    r.pipe(res);
  });
  up.on('error', () => {
    res.writeHead(502, { 'content-type': 'application/json' });
    res.end('{"error":{"code":"bad_gateway","message":"valkyr-server is not reachable"}}');
  });
  req.pipe(up);
}

createServer(async (req, res) => {
  const url = new URL(req.url, 'http://localhost');
  if (api && (url.pathname.startsWith('/v1/') || url.pathname === '/metrics')) return proxy(req, res);
  let path = normalize(decodeURIComponent(url.pathname)).replace(/^([/\\])+/, '');
  let file = join(root, path);
  if (!file.startsWith(root)) {
    res.writeHead(403).end();
    return;
  }
  try {
    const s = await stat(file);
    if (s.isDirectory()) file = join(file, 'index.html');
  } catch {
    // Unknown paths fall back to the app shell (hash routing makes this rare).
    file = join(root, 'index.html');
  }
  try {
    const body = await readFile(file);
    res.writeHead(200, {
      'content-type': TYPES[extname(file)] || 'application/octet-stream',
      'cache-control': 'no-store',
      'x-content-type-options': 'nosniff',
      'referrer-policy': 'no-referrer',
    });
    res.end(body);
  } catch {
    res.writeHead(404, { 'content-type': 'text/plain' }).end('not found');
  }
}).listen(port, '127.0.0.1', () => {
  console.log(`valkyr dashboard on http://127.0.0.1:${port}/ (serving ${root})${api ? ', api ' + api : ''}`);
});
