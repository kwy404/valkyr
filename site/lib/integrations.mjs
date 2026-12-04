// Integration catalog. Prefers docs/integrations-site.json (written by the
// integrations project) and falls back to the bridges in integrations/.
// The JSON is read tolerantly: a top level array, or { games: [...] } or
// { integrations: [...] }; each entry may use id or slug, and every text
// field may be a plain string or an object keyed by language code.

const EVENT_TYPES = ['frame', 'shot', 'ability', 'economy', 'item', 'sound', 'spawn', 'profile', 'decoy', 'match_end', 'client'];
const ACTIONS = ['kick', 'restrict', 'ban', 'review', 'shadow_queue', 'log'];

// Fallback categories and methods for the bridges in integrations/.
const FALLBACK = {
  'cs2-counterstrikesharp': { category: 'shooter', method: 'CounterStrikeSharp plugin (C#)' },
  'minecraft-paper': { category: 'sandbox', method: 'Paper plugin (Java)' },
  'rust-oxide': { category: 'sandbox', method: 'Oxide/uMod plugin (C#)' },
  garrysmod: { category: 'sandbox', method: 'Server side Lua addon' },
  fivem: { category: 'roleplay', method: 'Server resource (Lua)' },
  'dota2-custom-games': { category: 'moba', method: 'Custom game VScript (Lua)' },
  'http-bridge': { category: 'generic', method: 'Plain HTTP and JSON' },
};

/** Picks the text for a language from a string or a { lang: text } object. */
export function localized(v, lang) {
  if (v == null) return '';
  if (typeof v === 'string') return v;
  if (Array.isArray(v)) return v;
  return v[lang] ?? v.en ?? Object.values(v)[0] ?? '';
}

function fromSiteJson(raw) {
  const arr = Array.isArray(raw) ? raw : raw.games || raw.integrations || [];
  const repo = (raw && raw.project && raw.project.repository) || (raw && raw.project === 'valkyr-integrations' ? 'https://github.com/kwy404/valkyr-integrations' : null);
  return arr
    .filter((g) => g && (g.slug || g.id) && (g.name || g.game))
    .map((g) => ({
      slug: String(g.slug || g.id).replace(/[^a-z0-9-]/gi, '-').toLowerCase(),
      name: g.name || g.game,
      tags: Array.isArray(g.tags) ? g.tags : [],
      platform: g.platform || '',
      guide: g.guide || null,
      repo: g.in_main_repository === false && repo ? repo : null,
      category: String(g.category || 'other').toLowerCase().replace(/[^a-z0-9]+/g, '-'),
      method: g.method || '',
      events: Array.isArray(g.events) ? g.events : [],
      actions: Array.isArray(g.actions) ? g.actions : [],
      status: String(g.status || 'experimental').toLowerCase(),
      install: g.install || g.install_steps || g.steps || null,
      configure: g.configure || g.config || null,
      summary: g.summary || g.description || null,
      illustration: g.illustration || g.image || null,
      source: g.source || g.path || null,
      fromSiteJson: true,
    }));
}

function fromRepo(S) {
  const out = [];
  let dirs = [];
  try {
    dirs = S.readdir('integrations');
  } catch {
    return out;
  }
  for (const slug of dirs.sort()) {
    const readme = S.readOpt(`integrations/${slug}/README.md`);
    if (!readme) continue;
    const h1 = (readme.match(/^#\s+(.+)$/m) || [])[1] || slug;
    const name = h1.replace(/^valkyr bridge for\s+/i, '').replace(/\s*\(([^)]+)\)\s*$/, ' ($1)').trim() || slug;
    const status = /untested/i.test((readme.match(/^Status:.*$/m) || [''])[0]) ? 'untested' : 'experimental';
    const ticks = [...readme.matchAll(/`([a-z_]+)`/g)].map((m) => m[1]);
    const events = EVENT_TYPES.filter((e) => ticks.includes(e));
    const actions = ACTIONS.filter((a) => ticks.includes(a));
    const fb = FALLBACK[slug] || { category: 'other', method: '' };
    out.push({ slug, name: slug === 'http-bridge' ? 'Generic HTTP bridge' : name, category: fb.category, method: fb.method, events, actions, status, install: null, configure: null, summary: null, illustration: null, source: `integrations/${slug}`, readme });
  }
  return out;
}

/** Category labels from the site JSON, keyed by id (each a string or a { lang: text } object). */
export function categoryNames(S) {
  const raw = S.data.integrations;
  const out = {};
  if (raw && Array.isArray(raw.categories)) for (const c of raw.categories) if (c && c.id) out[c.id] = c.name;
  return out;
}

/** Status labels from the site JSON. */
export function statusNames(S) {
  const raw = S.data.integrations;
  return (raw && raw.statuses && typeof raw.statuses === 'object' && !Array.isArray(raw.statuses) && raw.statuses) || {};
}

/** The list used by the landing wall and the per game guide pages. */
export function integrationList(S) {
  if (S._integrations) return S._integrations;
  const raw = S.data.integrations;
  let list = raw ? fromSiteJson(raw) : [];
  if (!list.length) list = fromRepo(S);
  else {
    // Keep the repository README for entries that point at a bridge here.
    for (const g of list) {
      const dir = g.source && g.source.replace(/^\/?integrations\//, '').replace(/\/.*$/, '');
      const readme = dir && S.readOpt(`integrations/${dir}/README.md`);
      if (readme) g.readme = readme;
    }
  }
  S._integrations = list;
  return list;
}
