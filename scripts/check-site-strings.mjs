#!/usr/bin/env node
// Checks the site sources for translation gaps:
//   1. every key in site/i18n/en.json exists in pt, es and ja (and no extra keys);
//   2. no template or island holds a literal user-facing string: text between
//      tags, or aria-label, alt, title and placeholder values, must come from
//      a translation key. Names of products, games and code tokens are allowed.
// Exits 1 with a list of problems. Run: node scripts/check-site-strings.mjs
import { readFileSync, readdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..') + '/';
const LOCALES = ['en', 'pt', 'es', 'ja'];
const problems = [];

// 1. Keys.
const strings = Object.fromEntries(LOCALES.map((l) => [l, JSON.parse(readFileSync(`${ROOT}site/i18n/${l}.json`, 'utf8'))]));
const keys = (o) => Object.keys(o).filter((k) => !k.startsWith('_'));
const enKeys = new Set(keys(strings.en));
for (const l of LOCALES.slice(1)) {
  const own = new Set(keys(strings[l]));
  for (const k of enKeys) if (!own.has(k)) problems.push(`i18n/${l}.json: missing key ${k}`);
  for (const k of own) if (!enKeys.has(k)) problems.push(`i18n/${l}.json: key not in en.json: ${k}`);
  for (const k of enKeys) {
    const a = String(strings.en[k]).match(/\{[\w.]+\}/g) || [];
    const b = String(strings[l][k] ?? '').match(/\{[\w.]+\}/g) || [];
    if (own.has(k) && a.sort().join() !== b.sort().join()) problems.push(`i18n/${l}.json: placeholders differ for ${k}`);
  }
  if (strings[l]._meta && strings[l]._meta.untranslated) problems.push(`i18n/${l}.json: still marked untranslated`);
}

// 2. Literal strings in templates and islands.
// Words that are names, units or code and read the same in every language.
const ALLOW = /^(valkyr|VALKYR|valkyr[\w.-]*|Unity|Unreal Engine|Godot|Node|Python|Go|C#|C\+\+|C|Rust|Java|Lua|Docker|GitHub|SHA256SUMS|aim\.seq|[A-Z]{2,5}|\d[\w .:/%-]*|[\w.-]+\.(rs|mjs|js|toml|json|md|py|go|cs|lua|exe|msi|sh)|[a-z_]+(\.[a-z_]+)+|[a-z]+_[a-z_]+|Hz|ms|px|x\d+|deg\/s|case_|(GET|POST|PUT|PATCH|DELETE) \/[\w\/{}.-]*|[\w.-]+(\/[\w.{}-]+)+)$/;
const files = [
  ...readdirSync(ROOT + 'site/lib').filter((f) => f.endsWith('.mjs')).map((f) => 'site/lib/' + f),
  'site/templates/layout.html',
  'site/assets/site.js',
];
// Code helpers that build syntax highlighted code, not prose.
const SKIP_FILES = new Set(['site/lib/highlight.mjs', 'site/lib/md.mjs', 'site/lib/rust.mjs', 'site/lib/png.mjs']);
for (const rel of files) {
  if (SKIP_FILES.has(rel)) continue;
  const src = readFileSync(ROOT + rel, 'utf8')
    // drop comments
    .replace(/\/\*[\s\S]*?\*\//g, (c) => c.replace(/[^\n]/g, ''))
    .replace(/^\s*\/\/.*$/gm, '');
  const lines = src.split('\n');
  lines.forEach((line, i) => {
    if (line.includes('JSON.stringify')) return;
    const at = `${rel}:${i + 1}`;
    for (const m of line.matchAll(/>([^<>`]*?)</g)) {
      const text = m[1].replace(/\$\{[^}]*\}/g, ' ').replace(/&[a-z]+;/g, ' ').trim();
      if (!/[A-Za-z]{2,}/.test(text)) continue;
      if (/[{}()=;]|=>/.test(m[1]) && !/\$\{/.test(m[1])) continue; // JS code, not markup
      if (ALLOW.test(text)) continue;
      problems.push(`${at}: literal text "${text.slice(0, 50)}"`);
    }
    for (const m of line.matchAll(/\b(aria-label|alt|title|placeholder)="([^"$]*[A-Za-z]{2,}[^"$]*)"/g)) {
      if (ALLOW.test(m[2].trim())) continue;
      problems.push(`${at}: literal ${m[1]}="${m[2].slice(0, 50)}"`);
    }
  });
}

if (problems.length) {
  console.error(`site strings: ${problems.length} problem(s)\n  ` + problems.join('\n  '));
  process.exit(1);
}
console.log(`site strings: ${enKeys.size} keys present in ${LOCALES.join(', ')}; no literal user-facing strings in ${files.length - SKIP_FILES.size} source files`);
