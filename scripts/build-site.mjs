#!/usr/bin/env node
// Builds the valkyr website into docs/ (GitHub Pages serves /docs on main):
// the landing page and the documentation in four languages, search indexes,
// favicon, social card (og.svg, and og.png from site/art, drawn by
// scripts/render-og.mjs), banners, sitemap.xml,
// robots.txt, 404.html and .nojekyll.
//
//   node scripts/build-site.mjs           write everything
//   node scripts/build-site.mjs --check   fail when docs/ is out of date
//
// Inputs owned by other parts of the project are read at build time and are
// optional where they may not exist yet: docs/openapi.json,
// docs/config.example.toml, docs/data/*.json, docs/integrations-site.json,
// packaging/ASSETS.md, .github/workflows/release.yml, the Rust sources.
// Strings live in site/i18n/<lang>.json and docs prose in
// site/content/<lang>/docs/*.md (English is the fallback for both).
import { readFileSync, writeFileSync, existsSync, mkdirSync, readdirSync, statSync, unlinkSync, rmdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';

import { highlight, langOf, LANG_LABEL } from '../site/lib/highlight.mjs';
import { escHtml } from '../site/lib/md.mjs';
import * as art from '../site/lib/art.mjs';
import { ogStamp, readStamp } from '../site/lib/png.mjs';
import { buildLanding } from '../site/lib/landing.mjs';
import { buildDocs } from '../site/lib/docs.mjs';
import { renderPage } from '../site/lib/page.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..').replace(/\\/g, '/') + '/';
const CHECK = process.argv.includes('--check');
export const SITE = 'https://kwy404.github.io/valkyr/';
export const REPO = 'https://github.com/kwy404/valkyr';

// Files under docs/ that other parts of the project own. Never written or removed here.
const INPUTS = [/^assets\/installer\//, /^openapi\.json$/, /^schemas\//, /^config\.example\.toml$/, /^data\//, /^integrations-site\.json$/];

const read = (p) => readFileSync(ROOT + p, 'utf8');
const readOpt = (p) => (existsSync(ROOT + p) ? read(p) : null);
const jsonOpt = (p) => {
  const s = readOpt(p);
  if (s == null) return null;
  try {
    return JSON.parse(s);
  } catch (e) {
    console.warn(`warning: ${p} is not valid JSON (${e.message}); ignored`);
    return null;
  }
};

// ------------------------------------------------------------------ glyphfox

let toSvg;
try {
  ({ toSvg } = createRequire(ROOT + 'site/package.json')('glyphfox'));
} catch {
  console.error('glyphfox is missing. Install the site build dependency first:\n  cd site && npm ci');
  process.exit(1);
}
const iconCache = new Map();
const ICON_ALIAS = { info: 'circle-info', 'door-open': 'log-out', scale: 'list-checks', box: 'package' };
/** Inline glyphfox icon. Decorative unless a label is given. */
export function icon(name, size = 20, cls = '') {
  const key = `${name}|${size}|${cls}`;
  if (!iconCache.has(key)) {
    let svg = toSvg(ICON_ALIAS[name] || name, { size });
    if (cls) svg = svg.replace('class="glyphfox', `class="${cls} glyphfox`);
    iconCache.set(key, svg.replace(/\s*\n\s*/g, ''));
  }
  return iconCache.get(key);
}

// ------------------------------------------------------------------ languages

export const LANGS = [
  { code: 'en', hreflang: 'en', dir: '' },
  { code: 'pt', hreflang: 'pt-BR', dir: 'pt/' },
  { code: 'es', hreflang: 'es', dir: 'es/' },
  { code: 'ja', hreflang: 'ja', dir: 'ja/' },
];
const STRINGS = Object.fromEntries(LANGS.map((l) => [l.code, JSON.parse(read(`site/i18n/${l.code}.json`))]));
const missing = new Set();

/** Translator for one language: t(key, fallback?, vars?) with English fallback. */
function translator(code) {
  const own = STRINGS[code];
  const en = STRINGS.en;
  const t = (key, fallback, vars) => {
    let s = own[key];
    if (s === undefined) s = en[key];
    if (s === undefined) {
      if (fallback === undefined) missing.add(key);
      s = fallback === undefined ? key : fallback;
    }
    if (vars) s = String(s).replace(/\{(\w+)\}/g, (m, k) => (vars[k] !== undefined ? vars[k] : m));
    return s;
  };
  t.code = code;
  t.untranslated = !!(own._meta && own._meta.untranslated);
  return t;
}

// ------------------------------------------------------------------ code windows

let uid = 0;
export const nextId = (p) => `${p}${++uid}`;

function numbered(html) {
  // Wraps each line in a span; spans opened on one line are closed and reopened.
  const open = [];
  return html
    .split('\n')
    .map((line) => {
      const prefix = open.join('');
      const re = /<span class="[^"]*">|<\/span>/g;
      let m;
      while ((m = re.exec(line))) {
        if (m[0] === '</span>') open.pop();
        else open.push(m[0]);
      }
      return `<span class="ln">${prefix}${line || ' '}${'</span>'.repeat(open.length)}</span>`;
    })
    .join('');
}

/** A code window with title bar, line numbers and a copy button. */
export function codeWindow(t, code, lang, title = '', { lines = true } = {}) {
  const l = langOf(lang);
  const body = highlight(code.replace(/\s+$/, ''), l);
  return `<figure class="codewin">
<div class="codewin-bar"><span class="lights" aria-hidden="true"><i></i><i></i><i></i></span><span class="codewin-title">${escHtml(title || LANG_LABEL[l])}</span><span class="codewin-lang">${LANG_LABEL[l]}</span>${copyButton(t)}</div>
<pre class="code${lines ? ' numbered' : ''}" tabindex="0"><code class="lang-${l}">${lines ? numbered(body) : body}</code></pre>
</figure>`;
}

export function copyButton(t, text) {
  const data = text ? ` data-text="${escHtml(text)}"` : '';
  return `<button type="button" class="copybtn" v-data="copier()" @click="copy($event)" :class="{ 'is-done': done }"${data} aria-label="${escHtml(t('copy.code'))}"><span class="copy-idle">${icon('copy', 16)}</span><span class="copy-done">${icon('check', 16)}</span><span class="copy-text" aria-live="polite" v-text="done ? '${escHtml(t('copy.copied'))}' : ''"></span></button>`;
}

/** Tabbed code window. tabs: [{label, lang, code, title?}] */
export function codeTabs(t, tabs, title = '', label = '') {
  const id = nextId('ct');
  if (tabs.length === 1) return codeWindow(t, tabs[0].code, tabs[0].lang, tabs[0].title || title);
  const buttons = tabs
    .map((tb, k) => `<button type="button" role="tab" id="${id}-t${k}" aria-controls="${id}-p${k}" aria-selected="${k === 0}" tabindex="${k === 0 ? 0 : -1}" :aria-selected="String(sel === ${k})" :tabindex="sel === ${k} ? 0 : -1" @click="sel = ${k}">${escHtml(tb.label)}</button>`)
    .join('');
  const panels = tabs
    .map((tb, k) => {
      const l = langOf(tb.lang);
      return `<div role="tabpanel" id="${id}-p${k}" aria-labelledby="${id}-t${k}"${k ? ' hidden' : ''} :hidden="sel !== ${k}"><pre class="code numbered" tabindex="0"><code class="lang-${l}">${numbered(highlight(tb.code.replace(/\s+$/, ''), l))}</code></pre></div>`;
    })
    .join('');
  return `<figure class="codewin tabbed" v-data="tabs(${tabs.length})">
<div class="codewin-bar"><span class="lights" aria-hidden="true"><i></i><i></i><i></i></span><div role="tablist" class="codewin-tabs" aria-label="${escHtml(label || title || 'Code')}" @keydown="key($event)">${buttons}</div>${copyButton(t)}</div>
${panels}
</figure>`;
}

// ------------------------------------------------------------------ sources

/** Lines of a repository file, with optional range, fence or prefix strip. */
export function includeFile(args) {
  const path = args._[0];
  let src = readOpt(path);
  if (src == null) return null;
  src = src.replace(/\r\n/g, '\n');
  if (args.fence) {
    const re = new RegExp('```' + args.fence + '\\n([\\s\\S]*?)\\n```', 'g');
    const blocks = [...src.matchAll(re)].map((m) => m[1]);
    src = blocks[(+args.block || 1) - 1] || '';
  }
  let lines = src.split('\n');
  if (args.lines) {
    const [a, b] = args.lines.split('-').map(Number);
    lines = lines.slice(a - 1, b || a);
  }
  if (args.strip) lines = lines.map((l) => (l.startsWith(args.strip) ? l.slice(args.strip.length) : l.replace(/^\/\/!$/, '')));
  // Remove common indentation.
  const ind = Math.min(...lines.filter((l) => l.trim()).map((l) => l.match(/^\s*/)[0].length));
  if (Number.isFinite(ind) && ind > 0) lines = lines.map((l) => l.slice(ind));
  return lines.join('\n');
}

function gitDate() {
  try {
    return execFileSync('git', ['log', '-1', '--format=%cs'], { cwd: ROOT, encoding: 'utf8' }).trim();
  } catch {
    return '2026-12-04';
  }
}
const LASTMOD = gitDate();

// Release assets: the archive names from the release workflow, plus any
// installer names another part of the project lists in packaging/ASSETS.md.
function releaseAssets() {
  const assets = [];
  const wf = readOpt('.github/workflows/release.yml') || '';
  const re = /-\s*target:\s*([\w-]+)\s*\n\s*os:\s*[\w.-]+\s*\n\s*archive:\s*([\w.]+)/g;
  let m;
  while ((m = re.exec(wf))) assets.push({ name: `valkyr-${m[1]}.${m[2]}`, kind: 'archive' });
  const extra = readOpt('packaging/ASSETS.md');
  if (extra) {
    // One asset per table row, the name in backticks in the first column;
    // the section heading says what kind of file it is.
    let kind = 'archive';
    for (const line of extra.split('\n')) {
      const h = line.match(/^##\s+(.*)/);
      if (h) kind = /installer|setup/i.test(h[1]) ? 'setup' : /native|package/i.test(h[1]) ? 'installer' : /archive/i.test(h[1]) ? 'archive' : 'other';
      const m = line.match(/^\|\s*`(valkyr[^`\s]+)`\s*\|\s*([^|]*)\|\s*([^|]*)\|/);
      if (!m || kind === 'other') continue;
      const old = assets.find((x) => x.name === m[1]);
      if (old) old.note = m[3].trim();
      else assets.push({ name: m[1], kind, platform: m[2].trim(), note: m[3].trim() });
    }
  }
  const docker = (extra && extra.match(/ghcr\.io\/kwy404\/valkyr[\w-]*(?::latest)?/)) || (existsSync(ROOT + 'Dockerfile') ? ['ghcr.io/kwy404/valkyr-server'] : null);
  for (const a of assets) {
    const n = a.name.toLowerCase();
    a.os = /windows|msvc|\.msi$|\.exe$/.test(n) ? 'windows' : /apple|darwin|macos|\.pkg$|\.dmg$/.test(n) ? 'macos' : /linux|\.appimage$|\.deb$|\.rpm$/.test(n) ? 'linux' : 'other';
    a.arch = /aarch64|arm64/.test(n) ? 'arm64' : /x86_64|amd64|x64/.test(n) ? 'x64' : /universal/.test(n) ? 'universal' : '';
    a.format = n.endsWith('.tar.gz') ? 'tar.gz' : /\.(msi|exe|zip|pkg|dmg|appimage|deb|rpm)$/.test(n) ? n.split('.').pop().replace('appimage', 'AppImage') : a.kind === 'setup' ? 'app' : 'bin';
    a.url = `${REPO}/releases/latest/download/${a.name}`;
  }
  return { assets, docker: docker ? docker[0] : null, hasChecksums: /SHA256SUMS/.test(wf) };
}

// ------------------------------------------------------------------ output

const out = new Map();
const put = (rel, content) => out.set(rel, content);

function loadData() {
  return {
    eval: jsonOpt('docs/data/eval.json'),
    demo: jsonOpt('docs/data/demo.json'),
    mlEval: jsonOpt('docs/data/ml-eval.json'),
    mlDemo: jsonOpt('docs/data/ml-demo.json'),
    // VALKYR_INTEGRATIONS_JSON points at a local copy for previews before the file lands in docs/.
    integrations: jsonOpt('docs/integrations-site.json') ?? (process.env.VALKYR_INTEGRATIONS_JSON && existsSync(process.env.VALKYR_INTEGRATIONS_JSON) ? JSON.parse(readFileSync(process.env.VALKYR_INTEGRATIONS_JSON, 'utf8')) : null),
    openapi: jsonOpt('docs/openapi.json'),
    configExample: readOpt('docs/config.example.toml'),
    release: releaseAssets(),
    changelog: readOpt('CHANGELOG.md'),
  };
}

function main() {
  const data = loadData();
  const css = read('site/assets/site.css');
  const js = read('site/assets/site.js');
  const hallJs = read('site/assets/hall.js');
  const ver = (s) => createHash('sha256').update(s).digest('hex').slice(0, 10);
  put('assets/site.css', css);
  put('assets/site.js', js);
  put('assets/hall.js', hallJs);
  // Approved brand files (site/brand, see BRAND.md there).
  for (const f of readdirSync(ROOT + 'site/brand')) if (/\.(svg|png)$/.test(f)) put(`assets/brand/${f}`, readFileSync(ROOT + 'site/brand/' + f));
  // Operator panel screenshots (WebP, converted from the dashboard project).
  if (existsSync(ROOT + 'site/screens')) for (const f of readdirSync(ROOT + 'site/screens')) if (f.endsWith('.webp')) put(`assets/screens/${f}`, readFileSync(ROOT + 'site/screens/' + f));
  const shared = {
    ROOT,
    SITE,
    REPO,
    LANGS,
    LASTMOD,
    read,
    readOpt,
    readdir: (p) => readdirSync(ROOT + p).filter((n) => statSync(ROOT + p + '/' + n).isDirectory()),
    readdirFiles: (p) => (existsSync(ROOT + p) ? readdirSync(ROOT + p).filter((n) => statSync(ROOT + p + '/' + n).isFile()) : []),
    icon,
    codeWindow,
    codeTabs,
    copyButton,
    includeFile,
    nextId,
    translator,
    data,
    art,
    cssHref: (base) => `${base}assets/site.css?v=${ver(css)}`,
    jsHref: (base) => `${base}assets/site.js?v=${ver(js)}`,
    hallHref: (base) => `${base}assets/hall.js?v=${ver(hallJs)}`,
    layout: read('site/templates/layout.html'),
    pages: [],
  };
  buildLanding(shared, put);
  buildDocs(shared, put);

  // Static files.
  const en = translator('en');
  // Styled 404. GitHub Pages serves it at any depth, so links are absolute.
  renderPage(shared, put, {
    lang: 'en',
    path: '404.html',
    base: new URL(SITE).pathname,
    noindex: true,
    title: en('notFound.title') + ' | valkyr',
    description: en('notFound.body'),
    bodyClass: 'page-404',
    main: `<section class="wrap nf"><div><p class="nf-code">404</p><h1>${escHtml(en('notFound.title'))}</h1><p class="lead">${escHtml(en('notFound.body'))}</p><div class="hero-ctas"><a class="btn-vk btn-primary-vk" href="${new URL(SITE).pathname}">${escHtml(en('notFound.home'))}</a><a class="btn-vk btn-ghost-vk" href="${new URL(SITE).pathname}docs/">${escHtml(en('notFound.docs'))}</a></div></div><div class="nf-art" aria-hidden="true">${art.lostArt()}</div></section>`,
  });
  put('favicon.svg', art.faviconSvg());
  // Social card: the hall at night with the landing title. The PNG is drawn
  // from this SVG by scripts/render-og.mjs; its stamp must match.
  const ogSource = art.ogSvg({ title: en('hall.title'), sub: en('hall.titleSub'), url: SITE.replace(/^https?:\/\//, '').replace(/\/$/, '') });
  put('og.svg', ogSource);
  const ogPng = existsSync(ROOT + 'site/art/og.png') ? readFileSync(ROOT + 'site/art/og.png') : null;
  if (!ogPng || readStamp(ogPng) !== ogStamp(ogSource)) {
    const msg = 'site/art/og.png does not match docs/og.svg: run node scripts/build-site.mjs, node scripts/render-og.mjs, then build again';
    if (CHECK) {
      console.error(msg);
      process.exit(1);
    }
    console.warn('warning: ' + msg);
  }
  if (ogPng) put('og.png', ogPng);
  put('.nojekyll', '');
  put('robots.txt', `User-agent: *\nAllow: /\n\nSitemap: ${SITE}sitemap.xml\n`);
  const sm = shared.pages
    .map((p) => {
      const alts = p.alternates.map((a) => `    <xhtml:link rel="alternate" hreflang="${a.hreflang}" href="${a.href}"/>`).join('\n');
      return `  <url>\n    <loc>${p.loc}</loc>\n    <lastmod>${LASTMOD}</lastmod>\n${alts}\n  </url>`;
    })
    .join('\n');
  put('sitemap.xml', `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">\n${sm}\n</urlset>\n`);

  // Repository branding (assets/ at the repo root).
  const banner = { title: en('hall.title'), sub: en('hall.titleSub'), kicker: en('hero.eyebrow'), label: 'valkyr: ' + en('hall.title').replace(/\*/g, '') + ' ' + en('hall.titleSub') };
  const extra = new Map([
    ['assets/logo.svg', art.logoSvg(128, 'valkyr')],
    ['assets/banner-dark.svg', art.bannerSvg('dark', banner)],
    ['assets/banner-light.svg', art.bannerSvg('light', banner)],
  ]);

  // Every locale has every key, and no template holds literal text.
  try {
    execFileSync(process.execPath, [ROOT + 'scripts/check-site-strings.mjs'], { stdio: 'inherit' });
  } catch {
    process.exit(1);
  }
  validate();
  if (missing.size) {
    console.error(`missing string keys in site/i18n/en.json:\n  ${[...missing].join('\n  ')}`);
    process.exit(1);
  }
  if (CHECK) check(extra);
  else write(extra);
}

/** Text that Voodoo would read as an expression must stay inside <code>. */
function validate() {
  const problems = [];
  for (const [rel, content] of out) {
    if (!rel.endsWith('.html')) continue;
    const text = String(content)
      .replace(/<(script|style|pre|code|textarea|svg)\b[\s\S]*?<\/\1>/g, '')
      .replace(/<[^>]+>/g, '');
    const m = text.match(/\{[^{}\n]{0,60}\}/);
    if (m) problems.push(`${rel}: text "${m[0]}" outside <code> would be read by Voodoo.js`);
    if (/[\u2013\u2014]/.test(content)) problems.push(`${rel}: contains an en or em dash`);
  }
  if (problems.length) {
    console.error(problems.slice(0, 40).join('\n'));
    process.exit(1);
  }
}

function ownedFiles() {
  const files = [];
  const walk = (dir) => {
    for (const name of readdirSync(ROOT + dir)) {
      const rel = dir + name;
      if (statSync(ROOT + rel).isDirectory()) walk(rel + '/');
      else files.push(rel.slice('docs/'.length));
    }
  };
  if (existsSync(ROOT + 'docs')) walk('docs/');
  return files.filter((f) => !INPUTS.some((re) => re.test(f)));
}

function write(extra) {
  let written = 0;
  for (const [rel, content] of out) {
    const p = ROOT + 'docs/' + rel;
    mkdirSync(dirname(p), { recursive: true });
    const buf = Buffer.isBuffer(content) ? content : Buffer.from(content);
    if (existsSync(p) && readFileSync(p).equals(buf)) continue;
    writeFileSync(p, buf);
    written++;
  }
  for (const [rel, content] of extra) {
    mkdirSync(dirname(ROOT + rel), { recursive: true });
    writeFileSync(ROOT + rel, content);
  }
  let removed = 0;
  for (const f of ownedFiles()) {
    if (!out.has(f)) {
      unlinkSync(ROOT + 'docs/' + f);
      removed++;
    }
  }
  // Drop directories left empty.
  const prune = (dir) => {
    for (const name of readdirSync(dir)) {
      const p = join(dir, name);
      if (statSync(p).isDirectory()) {
        prune(p);
        if (!readdirSync(p).length) rmdirSync(p);
      }
    }
  };
  prune(ROOT + 'docs');
  const htmlCount = [...out.keys()].filter((k) => k.endsWith('.html')).length;
  console.log(`site: ${out.size} files (${htmlCount} pages), ${written} written, ${removed} removed`);
}

function check(extra) {
  const stale = [];
  for (const [rel, content] of out) {
    const p = ROOT + 'docs/' + rel;
    const buf = Buffer.isBuffer(content) ? content : Buffer.from(content);
    if (!existsSync(p) || !readFileSync(p).equals(buf)) stale.push('docs/' + rel);
  }
  for (const [rel, content] of extra) if (!existsSync(ROOT + rel) || read(rel) !== content) stale.push(rel);
  for (const f of ownedFiles()) if (!out.has(f)) stale.push(`docs/${f} (not generated any more)`);
  if (stale.length) {
    console.error(`site is out of date (run node scripts/build-site.mjs):\n  ${stale.slice(0, 30).join('\n  ')}${stale.length > 30 ? `\n  ... and ${stale.length - 30} more` : ''}`);
    process.exit(1);
  }
  console.log(`site: up to date (${out.size} files)`);
}

main();
