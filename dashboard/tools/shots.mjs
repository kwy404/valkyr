// Renders docs/screens/*.png with a locally installed Chrome or Edge in
// headless mode. Needs the dev server running (npm run serve).
//
//   node tools/shots.mjs [--base http://127.0.0.1:7431] [--browser path]

import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, rmSync } from 'node:fs';
import { join, dirname, resolve } from 'node:path';
import { tmpdir } from 'node:os';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const arg = (name, def) => { const i = process.argv.indexOf('--' + name); return i > 0 ? process.argv[i + 1] : def; };
const base = arg('base', 'http://127.0.0.1:7431');

const candidates = [
  arg('browser', ''),
  process.env.CHROME_PATH || '',
  'C:/Program Files/Google/Chrome/Application/chrome.exe',
  'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  '/usr/bin/google-chrome',
  '/usr/bin/chromium',
  '/usr/bin/microsoft-edge'
].filter(Boolean);
const browser = candidates.find((p) => existsSync(p));
if (!browser) { console.error('No Chrome or Edge found. Pass --browser <path>.'); process.exit(1); }

// name, route, theme, width, height
const shots = [
  ['login-dark', '', 'dark', 1440, 900],
  ['login-light', '', 'light', 1440, 900],
  ['login-mobile', '', 'dark', 390, 844],
  ['overview-dark', '#/overview', 'dark', 1440, 1500],
  ['overview-light', '#/overview', 'light', 1440, 1500],
  ['matches', '#/matches', 'dark', 1440, 1100],
  ['player', '#/player/featured', 'dark', 1440, 1300],
  ['review', '#/review', 'dark', 1440, 1600],
  ['rules', '#/rules', 'dark', 1440, 1300],
  ['tiers', '#/tiers', 'light', 1440, 1200],
  ['integrations', '#/integrations', 'dark', 1440, 1100],
  ['webhooks', '#/webhooks', 'dark', 1440, 1300],
  ['bans', '#/bans', 'light', 1440, 1100],
  ['team', '#/team', 'dark', 1440, 1000],
  ['settings', '#/settings', 'dark', 1440, 1000],
  ['overview-mobile', '#/overview', 'dark', 390, 1600],
  ['review-mobile', '#/review', 'light', 390, 1600]
];

const out = join(root, 'docs', 'screens');
mkdirSync(out, { recursive: true });
const profile = mkdtempSync(join(tmpdir(), 'vk-shots-'));
try {
  for (const [name, route, theme, w, h] of shots) {
    const q = route ? `?demo=1&still=1&lang=en&theme=${theme}${route}` : `?still=1&lang=en&theme=${theme}`;
    const file = join(out, name + '.png');
    execFileSync(browser, [
      '--headless=new', '--disable-gpu', '--hide-scrollbars', '--no-first-run', '--no-default-browser-check',
      `--user-data-dir=${profile}`, `--window-size=${w},${h}`, '--virtual-time-budget=6000',
      `--screenshot=${file}`, `${base}/${q}`
    ], { stdio: 'ignore', timeout: 60000 });
    console.log('wrote docs/screens/' + name + '.png');
  }
} finally {
  rmSync(profile, { recursive: true, force: true });
}
