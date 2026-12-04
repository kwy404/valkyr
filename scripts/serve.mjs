#!/usr/bin/env node
// Serves docs/ the way GitHub Pages does, under /valkyr/, for local previews:
//   node scripts/serve.mjs [port]      (default 4173)
// Unknown paths get docs/404.html with status 404.
import { createServer } from 'node:http';
import { readFile, stat } from 'node:fs/promises';
import { extname, join, normalize, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..', 'docs');
const PORT = Number(process.argv[2] || process.env.PORT || 4173);
const PREFIX = '/valkyr/';
const TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.webp': 'image/webp',
  '.xml': 'application/xml; charset=utf-8',
  '.txt': 'text/plain; charset=utf-8',
  '.toml': 'text/plain; charset=utf-8',
};

async function file(p) {
  try {
    const s = await stat(p);
    if (s.isDirectory()) return file(join(p, 'index.html'));
    return { path: p, body: await readFile(p) };
  } catch {
    return null;
  }
}

createServer(async (req, res) => {
  const url = new URL(req.url, 'http://localhost');
  if (url.pathname === '/' || url.pathname === '/valkyr') {
    res.writeHead(302, { Location: PREFIX });
    return res.end();
  }
  let rel = url.pathname.startsWith(PREFIX) ? url.pathname.slice(PREFIX.length) : null;
  let hit = null;
  if (rel !== null) {
    rel = decodeURIComponent(rel);
    const p = normalize(join(ROOT, rel));
    if (p.startsWith(ROOT)) hit = await file(p);
  }
  if (!hit) {
    const nf = await file(join(ROOT, '404.html'));
    res.writeHead(404, { 'Content-Type': TYPES['.html'] });
    return res.end(nf ? nf.body : 'not found');
  }
  res.writeHead(200, { 'Content-Type': TYPES[extname(hit.path)] || 'application/octet-stream', 'Cache-Control': 'no-cache' });
  res.end(hit.body);
}).listen(PORT, '127.0.0.1', () => console.log(`valkyr site on http://127.0.0.1:${PORT}${PREFIX}`));
