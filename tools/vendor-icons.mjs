// Adds glyphfox icons to the vendored subset used by the build.
//
//   npm install --no-save glyphfox@1.3.1
//   node tools/vendor-icons.mjs radar shield-check ...
//
// Only the drawing (the inner SVG of the 24 grid) is kept; tags, categories
// and animation data are dropped to keep the file small.

import { readFile, writeFile } from 'node:fs/promises';
import { existsSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const target = join(root, 'vendor', 'glyphfox-1.3.1-icons.json');
const source = process.env.GLYPHFOX_ICONS || join(root, 'node_modules', 'glyphfox', 'dist', 'icons.json');

const all = JSON.parse(await readFile(source, 'utf8'));
const subset = existsSync(target) ? JSON.parse(await readFile(target, 'utf8')) : {};
const wanted = process.argv.slice(2);
const unknown = wanted.filter((n) => !all[n]);
if (unknown.length) {
  console.error('not in glyphfox: ' + unknown.join(', '));
  process.exit(1);
}
for (const n of wanted) subset[n] = all[n].body;
const sorted = Object.fromEntries(Object.keys(subset).sort().map((k) => [k, subset[k]]));
await writeFile(target, JSON.stringify(sorted, null, 0) + '\n');
console.log(`${Object.keys(sorted).length} icons in ${target}`);
