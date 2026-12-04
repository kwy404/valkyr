#!/usr/bin/env node
// Draws the social card: docs/og.svg (written by build-site.mjs) rendered at
// 1200 x 630 with the site fonts by a headless Chrome, stamped with a hash of
// the SVG and saved as site/art/og.png. The build copies it to docs/og.png.
//
//   node scripts/build-site.mjs && node scripts/render-og.mjs && node scripts/build-site.mjs
//
// Set CHROME to the browser binary when it is not in a usual place.
import { readFileSync, writeFileSync, existsSync, mkdtempSync } from 'node:fs';
import { spawn } from 'node:child_process';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { stampPng, ogStamp } from '../site/lib/png.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const svg = readFileSync(join(ROOT, 'docs/og.svg'), 'utf8');
const CANDIDATES = [
  process.env.CHROME,
  'C:/Program Files/Google/Chrome/Application/chrome.exe',
  'C:/Program Files (x86)/Google/Chrome/Application/chrome.exe',
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  '/usr/bin/google-chrome',
  '/usr/bin/chromium',
  '/usr/bin/chromium-browser',
].filter(Boolean);
const chrome = CANDIDATES.find((p) => existsSync(p));
if (!chrome) {
  console.error('render-og: no Chrome found; set CHROME to its path');
  process.exit(1);
}

const FONTS = 'https://fonts.googleapis.com/css2?family=Instrument+Serif:ital@0;1&family=Sora:wght@400;500&family=JetBrains+Mono:wght@400;500&display=block';
const html = `<!doctype html><html><head><meta charset="utf-8"><link rel="stylesheet" href="${FONTS}"><style>html,body{margin:0;background:#020306}svg{display:block}</style></head><body>${svg}</body></html>`;

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const port = 9700 + Math.floor(Math.random() * 200);
const proc = spawn(chrome, ['--headless=new', '--disable-gpu', '--hide-scrollbars', `--remote-debugging-port=${port}`, `--user-data-dir=${mkdtempSync(join(tmpdir(), 'og'))}`, '--window-size=1200,630', 'about:blank'], { stdio: 'ignore' });
try {
  let ws;
  for (let i = 0; i < 100 && !ws; i++) {
    try {
      const page = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((x) => x.type === 'page');
      if (page) ws = new WebSocket(page.webSocketDebuggerUrl);
    } catch {}
    if (!ws) await sleep(150);
  }
  await new Promise((r) => ws.addEventListener('open', r));
  let id = 0;
  const wait = new Map();
  ws.addEventListener('message', (e) => {
    const m = JSON.parse(e.data);
    if (m.id && wait.has(m.id)) wait.get(m.id)(m), wait.delete(m.id);
  });
  const send = (method, params = {}) => new Promise((r) => (wait.set(++id, r), ws.send(JSON.stringify({ id, method, params }))));
  await send('Emulation.setDeviceMetricsOverride', { width: 1200, height: 630, deviceScaleFactor: 1, mobile: false });
  await send('Page.enable');
  const tree = await send('Page.getFrameTree');
  await send('Page.setDocumentContent', { frameId: tree.result.frameTree.frame.id, html });
  const ok = await send('Runtime.evaluate', {
    awaitPromise: true,
    returnByValue: true,
    expression: `(async () => { await new Promise((r) => (document.querySelector('link').sheet ? r() : document.querySelector('link').addEventListener('load', r))); await Promise.all(['92px "Instrument Serif"', 'italic 92px "Instrument Serif"', '27px Sora', '17px "JetBrains Mono"'].map((f) => document.fonts.load(f))); await document.fonts.ready; return ['92px "Instrument Serif"', 'italic 92px "Instrument Serif"', '27px Sora', '17px "JetBrains Mono"'].every((f) => document.fonts.check(f)); })()`,
  });
  if (!ok.result.result.value) throw new Error('the site fonts did not load (offline?)');
  await sleep(300);
  const shot = await send('Page.captureScreenshot', { format: 'png', clip: { x: 0, y: 0, width: 1200, height: 630, scale: 1 } });
  const png = stampPng(Buffer.from(shot.result.data, 'base64'), ogStamp(svg));
  writeFileSync(join(ROOT, 'site/art/og.png'), png);
  console.log(`render-og: site/art/og.png (${png.length} bytes)`);
  ws.close();
} finally {
  proc.kill();
}
process.exit(0);
