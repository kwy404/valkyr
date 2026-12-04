// Lists translation keys used in src/ that src/i18n/en.json lacks.
//   node tools/i18n-keys.mjs
import { readFile, readdir } from 'node:fs/promises';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const src = join(dirname(fileURLToPath(import.meta.url)), '..', 'src');
const files = [join(src, 'index.html')];
for (const d of ['views', 'js']) for (const f of await readdir(join(src, d))) files.push(join(src, d, f));
const used = new Set();
for (const f of files) {
  const text = await readFile(f, 'utf8');
  for (const m of text.matchAll(/\bt\('([a-zA-Z0-9_.]+)'/g)) used.add(m[1]);
}
const en = JSON.parse(await readFile(join(src, 'i18n', 'en.json'), 'utf8'));
const missing = [...used].filter((k) => !(k in en)).sort();
console.log(missing.join('\n'));
console.error(`${used.size} static keys used, ${missing.length} missing in en.json`);
