// The documentation section: docs/docs/<page>.html (English) and
// docs/<lang>/docs/<page>.html, with a sidebar, an on page table of
// contents, prev/next links, breadcrumbs (and BreadcrumbList JSON-LD) and a
// prebuilt search index per language (docs/<lang>/docs/search.json).
// Prose comes from site/content/<lang>/docs/<slug>.md, falling back to
// English; reference tables are generated from the Rust sources,
// docs/openapi.json and docs/data/eval.json at build time.
import { render, parseFrontMatter, escHtml as esc, inline } from './md.mjs';
import { renderPage } from './page.mjs';
import { createApi } from './openapi.mjs';
import { configTable, rulePairs, ruleSummaries, structFields } from './rust.mjs';
import { integrationList, localized, statusNames } from './integrations.mjs';
import { seqFpTable } from './landing2.mjs';

export const NAV = [
  ['start', ['index', 'quick-start', 'concepts', 'your-own-game']],
  ['detect', ['protection-tiers', 'detectors', 'ml-model', 'threat-model']],
  ['server', ['configuration', 'api', 'webhooks', 'bans-appeals', 'community-review', 'dashboard']],
  ['sdk', ['client-sdk', 'sdk-rust', 'sdk-c', 'sdk-cpp', 'sdk-csharp', 'sdk-godot']],
  ['games', []],
  ['project', ['privacy', 'faq', 'changelog']],
];

const CORE = 'crates/valkyr-core/src/';
const SERVER = 'crates/valkyr-server/src/';

function content(S, lang, slug) {
  const own = S.readOpt(`site/content/${lang}/docs/${slug}.md`);
  const src = own ?? S.readOpt(`site/content/en/docs/${slug}.md`);
  if (src == null) throw new Error(`missing site/content/en/docs/${slug}.md`);
  const { meta, body } = parseFrontMatter(src);
  return { meta, body, fallback: own == null && lang !== 'en' };
}

export function buildDocs(S, put) {
  const games = integrationList(S);
  S.integrationStatuses = statusNames(S);
  const nav = NAV.map(([g, pages]) => [g, g === 'games' ? games.map((x) => `games/${x.slug}`) : pages]);
  const order = nav.flatMap(([, pages]) => pages);
  const sources = {};
  const src = (p) => (sources[p] ??= S.readOpt(p) || '');
  const coreAll = () => S.readdirFiles(CORE).filter((f) => f.endsWith('.rs')).map((f) => src(CORE + f));
  const clientProto = () => src('crates/valkyr-client/src/protocol.rs');

  for (const L of S.LANGS) {
    const t = S.translator(L.code);
    const index = [];
    // Titles first, for the sidebar and prev/next.
    const pages = order.map((slug) => {
      if (slug.startsWith('games/')) {
        const g = games.find((x) => `games/${x.slug}` === slug);
        const name = localized(g.name, L.code);
        return { slug, title: name, nav: name, description: t('docs.gameDesc', undefined, { name }), game: g };
      }
      const c = content(S, L.code, slug);
      return { slug, title: c.meta.title, nav: c.meta.nav || c.meta.title, description: c.meta.description || '', c };
    });
    const titleOf = Object.fromEntries(pages.map((p) => [p.slug, p.nav]));

    for (const [k, p] of pages.entries()) {
      const depth = p.slug.split('/').length; // docs/x.html -> 1, docs/games/x.html -> 2
      const docsRoot = '../'.repeat(depth - 1);
      const homeRoot = '../'.repeat(depth);
      const link = (href) => {
        let m;
        if ((m = href.match(/^doc:([\w/-]+)(#.*)?$/))) return `${docsRoot}${m[1]}.html${m[2] || ''}`;
        if ((m = href.match(/^home:(#.*)?$/))) return `${homeRoot}${m[1] || ''}` || './';
        if ((m = href.match(/^repo:(.*)$/))) return `${S.REPO}/blob/main/${m[1]}`;
        return href;
      };
      const hooks = makeHooks(S, t, L, { link, src, coreAll, clientProto, games, docsRoot, titleOf });
      let bodyHtml;
      let toc;
      let fallback = false;
      if (p.game) ({ html: bodyHtml, toc } = gamePage(S, t, L, p.game, hooks));
      else if (p.slug === 'changelog' && S.data.changelog && (L.code === 'en' || p.c.fallback)) {
        const body = S.data.changelog.replace(/^#\s+.*\n/, '');
        ({ html: bodyHtml, toc } = render(body, hooks));
        fallback = L.code !== 'en';
      } else {
        ({ html: bodyHtml, toc } = render(p.c.body, hooks));
        fallback = p.c.fallback;
      }
      // Pages are written as docs/<slug>.md in English, so "../assets/" means the site
      // root there; translated pages sit one folder deeper.
      const siteRoot = homeRoot + '../'.repeat(L.dir.split('/').length - 1);
      bodyHtml = bodyHtml.replace(/(src|href|srcset)="\.\.\/assets\//g, `$1="${siteRoot}assets/`);
      if (hooks.extraToc.length) toc = toc.concat(hooks.extraToc);
      const prev = pages[k - 1];
      const next = pages[k + 1];
      const groupOf = nav.find(([, list]) => list.includes(p.slug));
      const crumbs = [
        { name: t('nav.home'), href: homeRoot || './', abs: S.SITE + L.dir },
        { name: t('docs.home'), href: `${docsRoot}index.html`, abs: `${S.SITE}${L.dir}docs/` },
      ];
      if (p.slug !== 'index') crumbs.push({ name: p.nav, href: null, abs: `${S.SITE}${L.dir}docs/${p.slug}.html` });
      const sidebar = nav
        .filter(([, list]) => list.length)
        .map(([g, list]) => `<div class="side-group"><h2>${esc(t('docs.group.' + g))}</h2><ul>${list
          .map((s) => `<li><a href="${docsRoot}${s}.html"${s === p.slug ? ' aria-current="page" class="current"' : ''}>${esc(titleOf[s])}</a></li>`)
          .join('')}</ul></div>`)
        .join('');
      const tocHtml = toc.length
        ? `<nav class="toc" aria-labelledby="toc-h"><h2 id="toc-h">${esc(t('docs.onThisPage'))}</h2><ul>${toc
            .filter((x) => x.level <= 3)
            .slice(0, 60)
            .map((x) => `<li class="l${x.level}"><a href="#${x.id}">${esc(x.text)}</a></li>`)
            .join('')}</ul></nav>`
        : '';
      const search = `<div class="docs-search" v-data="docSearch()" v-init="init($el)" data-index="${docsRoot}search.json" data-root="${docsRoot}" @click.outside="close()">
<label class="sr-only" for="ds-input">${esc(t('docs.search'))}</label>
<div class="ds-field">${S.icon('search', 16)}<input id="ds-input" type="search" autocomplete="off" spellcheck="false" placeholder="${esc(t('docs.searchPlaceholder'))}" role="combobox" aria-autocomplete="list" aria-expanded="false" aria-controls="ds-list" :aria-expanded="String(open)" :aria-activedescendant="active >= 0 ? 'ds-opt-' + active : ''" v-model="q" @input="search()" @focus="load()" @keydown="key($event)"><kbd aria-hidden="true">/</kbd></div>
<ul id="ds-list" role="listbox" class="ds-list" aria-label="${esc(t('docs.search'))}" hidden :hidden="!open">
<li v-for="(r, i) in results" :key="r.u" role="option" :id="'ds-opt-' + i" :aria-selected="String(i === active)" :class="{ active: i === active }" @mousemove="active = i" @click="go(i)"><b v-text="r.t"></b><span v-text="r.p"></span></li>
<li v-if="q && !results.length" class="ds-none" role="presentation">${esc(t('docs.searchNone'))}</li>
</ul>
<p class="sr-only" aria-live="polite" v-text="status"></p>
</div>`;
      const pn = `<nav class="prevnext" aria-label="${esc(t('docs.prev'))} / ${esc(t('docs.next'))}">${prev ? `<a class="pn prev" href="${docsRoot}${prev.slug}.html"><small>${S.icon('arrow-left', 14)}${esc(t('docs.prev'))}</small><b>${esc(prev.nav)}</b></a>` : '<span></span>'}${next ? `<a class="pn next" href="${docsRoot}${next.slug}.html"><small>${esc(t('docs.next'))}${S.icon('arrow-right', 14)}</small><b>${esc(next.nav)}</b></a>` : ''}</nav>`;
      const editPath = p.game ? (p.game.repo ? null : p.game.fromSiteJson ? 'docs/integrations-site.json' : `${p.game.source}/README.md`) : `site/content/${fallback ? 'en' : L.code}/docs/${p.slug}.md`;
      const main = `<div class="docs-layout">
<aside class="docs-side" v-data="{ open: false }" aria-label="${esc(t('docs.title'))}">
<button type="button" class="docs-menu-btn" aria-controls="docs-nav" aria-expanded="false" :aria-expanded="String(open)" @click="open = !open">${S.icon('menu', 18)}<span>${esc(t('docs.menu'))}</span></button>
<div class="docs-side-inner" id="docs-nav" :class="{ open: open }">${search}<nav aria-label="${esc(t('docs.title'))}">${sidebar}</nav></div>
</aside>
<article class="docs-main" aria-labelledby="doc-title">
<nav class="crumbs" aria-label="${esc(t('a11y.breadcrumb'))}"><ol>${crumbs.map((c) => `<li>${c.href ? `<a href="${c.href}">${esc(c.name)}</a>` : `<span aria-current="page">${esc(c.name)}</span>`}</li>`).join('')}</ol></nav>
<header class="doc-head"><p class="eyebrow"><span class="eb-mark" aria-hidden="true"></span>${esc(t('docs.group.' + (groupOf ? groupOf[0] : 'start')))}</p><h1 id="doc-title">${esc(p.title)}</h1>${p.description ? `<p class="doc-lead">${inline(p.description, link)}</p>` : ''}</header>
${fallback ? `<p class="untranslated">${S.icon('globe', 16)}<span>${esc(t('docs.untranslated'))}</span></p>` : ''}
<div class="prose"${fallback ? ' lang="en"' : ''}>
${bodyHtml}
</div>
<p class="edit"><a href="${editPath ? `${S.REPO}/blob/main/${editPath}` : `${p.game.repo}/tree/main/${p.game.source}`}">${S.icon('code', 14)}${esc(t('docs.edit'))}</a></p>
${pn}
</article>
<aside class="docs-toc">${tocHtml}</aside>
</div>`;
      renderPage(S, put, {
        lang: L.code,
        path: `docs/${p.slug === 'index' ? '' : p.slug + '.html'}`,
        // Keep titles under 60 characters: long game names drop the "docs" word.
        title: p.slug === 'index' || p.title.length > 45 ? `${p.title} | valkyr` : `${p.title} | valkyr docs`,
        description: stripTags(p.description) || t('meta.description'),
        bodyClass: 'page-docs',
        ogType: 'article',
        main,
        jsonld: [
          {
            '@context': 'https://schema.org',
            '@type': 'BreadcrumbList',
            itemListElement: crumbs.map((c, i) => ({ '@type': 'ListItem', position: i + 1, name: c.name, item: c.abs })),
          },
        ],
      });
      // Search entries: the page and each h2 section.
      const text = stripTags(bodyHtml);
      index.push({ t: p.title, p: t('docs.group.' + (groupOf ? groupOf[0] : 'start')), u: `${p.slug}.html`, x: (stripTags(p.description) + ' ' + text).slice(0, 1200) });
      const sections = bodyHtml.split(/<h2 id="/).slice(1);
      for (const s of sections) {
        const id = s.slice(0, s.indexOf('"'));
        const head = stripTags(s.slice(s.indexOf('>') + 1, s.indexOf('</h2>'))).replace(/#$/, '');
        index.push({ t: head, p: p.title, u: `${p.slug}.html#${id}`, x: stripTags(s.slice(s.indexOf('</h2>'))).slice(0, 600) });
      }
    }
    put(`${L.dir}docs/search.json`, JSON.stringify(index));
  }
}

// The docs index lives at docs/index.html; renderPage maps 'docs/' to it.

const stripTags = (h) =>
  String(h || '')
    .replace(/<(script|style|svg)\b[\s\S]*?<\/\1>/g, ' ')
    .replace(/<[^>]+>/g, ' ')
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&quot;/g, '"')
    .replace(/&amp;/g, '&')
    .replace(/\s+/g, ' ')
    .trim();

function makeHooks(S, t, L, env) {
  const { link, src, coreAll, clientProto, games, docsRoot } = env;
  const hooks = {
    link,
    extraToc: [],
    code: (code, lang, meta) => S.codeWindow(t, code, lang, (meta.match(/title="([^"]+)"/) || [])[1] || ''),
    tabs: (body) => {
      // ::: tabs with ```lang label="..." blocks inside.
      const tabs = [...body.matchAll(/```\s*([\w#+.-]*)\s*(?:label="([^"]+)")?(?:\s*title="([^"]+)")?\n([\s\S]*?)\n```/g)].map((m) => ({ lang: m[1], label: m[2] || m[1], title: m[3] || '', code: m[4] }));
      return S.codeTabs(t, tabs, '', tabs.map((x) => x.label).join(', '));
    },
    callout: (kind, title, inner) => {
      const ic = { note: 'circle-info', warn: 'triangle-alert', tip: 'sparkles', danger: 'shield-alert' }[kind] || 'circle-info';
      return `<div class="callout callout-${kind}">${S.icon(ic, 18)}<div>${title ? `<p class="callout-title">${title}</p>` : ''}${inner}</div></div>`;
    },
    include: (args) => {
      const code = S.includeFile(args);
      if (code == null) return `<p class="muted">${esc(args._[0])}</p>`;
      return S.codeWindow(t, code, args.lang || args._[0].split('.').pop(), args.title || args._[0].split('/').pop());
    },
    gen: (name, args) => gen(S, t, L, name, args, { src, coreAll, clientProto, games, docsRoot, link, hooks }),
  };
  return hooks;
}

function optionTable(t, rows, prefix) {
  return `<div class="tbl-wrap" tabindex="0" role="region" aria-label="${esc(prefix || t('docs.option'))}"><table class="opts"><thead><tr><th scope="col">${esc(t('docs.option'))}</th><th scope="col">${esc(t('docs.type'))}</th><th scope="col">${esc(t('docs.default'))}</th><th scope="col">${esc(t('docs.description'))}</th></tr></thead><tbody>${rows
    .map((r) => `<tr><td><code>${esc(prefix ? `${prefix}.${r.name}` : r.name)}</code></td><td><code>${esc(r.type.replace(/^crate::\w+::/, '').replace(/^valkyr_core::/, ''))}</code></td><td>${r.value === 'required' ? `<span class="req">${esc(t('docs.required'))}</span>` : r.value === 'unset' ? `<span class="muted">${esc(t('docs.unset'))}</span>` : `<code>${esc(r.value)}</code>`}</td><td>${inline(r.doc || '')}</td></tr>`)
    .join('')}</tbody></table></div>`;
}

const pctS = (x) => `${(x * 100).toFixed(x === 1 || x === 0 ? 0 : 1)}%`;

function gen(S, t, L, name, args, env) {
  const { src, coreAll, clientProto, games, docsRoot } = env;
  const note = (source) => `<p class="gen-note">${S.icon('sparkles', 14)}${esc(t('docs.generated', undefined, { source }))}</p>`;
  switch (name) {
    case 'config': {
      // @gen config <file> <Struct> [prefix=...]
      const file = args._[0];
      const rows = configTable(src(file), args._[1], [...coreAll(), clientProto(), src(SERVER + 'config.rs')]);
      if (!rows) return `<p class="muted">${esc(args._[1])}</p>`;
      const shown = rows.filter((r) => !/Config$|Section$|^Policy$/.test(r.type) || r.value !== 'section');
      return optionTable(t, shown, args.prefix) + note(`${file} (${args._[1]})`);
    }
    case 'rules': {
      // @gen rules <file> [family]
      const file = args._[0];
      const llr = Object.fromEntries(rulePairs(src(CORE + 'trust.rs'), 'default_rule_llr').map((x) => [x.rule, x.llr]));
      const fam = args._[1];
      const rules = ruleSummaries(src(file)).filter((r, i, a) => a.findIndex((x) => x.rule === r.rule) === i && (!fam || r.rule.startsWith(fam)));
      if (!rules.length) return '';
      return `<div class="tbl-wrap" tabindex="0" role="region" aria-label="${esc(t('docs.rule'))}"><table class="opts"><thead><tr><th scope="col">${esc(t('docs.rule'))}</th><th scope="col" class="num">${esc(t('docs.weight'))}</th><th scope="col">${esc(t('docs.summary'))}</th></tr></thead><tbody>${rules
        .map((r) => `<tr><td><code>${esc(r.rule)}</code></td><td class="num">${llr[r.rule] != null ? llr[r.rule] : '1.0'}</td><td>${r.summary ? `<code class="fmt">${esc(r.summary.replace(/\{[^}]*\}/g, 'N'))}</code>` : ''}</td></tr>`)
        .join('')}</tbody></table></div>${note(file)}`;
    }
    case 'llr': {
      const pairs = rulePairs(src(CORE + 'trust.rs'), 'default_rule_llr');
      return `<div class="tbl-wrap" tabindex="0" role="region" aria-label="${esc(t('docs.weight'))}"><table class="opts compact"><thead><tr><th scope="col">${esc(t('docs.rule'))}</th><th scope="col" class="num">${esc(t('docs.weight'))}</th></tr></thead><tbody>${pairs.map((p) => `<tr><td><code>${esc(p.rule)}</code></td><td class="num">${p.llr}</td></tr>`).join('')}</tbody></table></div>${note(CORE + 'trust.rs')}`;
    }
    case 'eval-cheats': {
      const ev = S.data.eval;
      if (!ev) return '';
      return `<div class="tbl-wrap" tabindex="0" role="region" aria-label="${esc(t('eval.title'))}"><table class="data"><thead><tr><th scope="col">${esc(t('eval.cheat'))}</th><th scope="col" class="num">${esc(t('eval.matches'))}</th><th scope="col" class="num">${esc(t('eval.detection'))}</th><th scope="col" class="num">${esc(t('eval.anyFlag'))}</th><th scope="col" class="num">${esc(t('eval.ttd'))}</th></tr></thead><tbody>${ev.cheats
        .map((c) => `<tr><th scope="row">${esc(t('cheat.' + c.cheat, c.cheat))}</th><td class="num">${c.matches}</td><td class="num">${pctS(c.detection_rate)}</td><td class="num">${pctS(c.any_flag_rate)}</td><td class="num">${c.median_ttd_s == null ? '-' : c.median_ttd_s + ' s'}</td></tr>`)
        .join('')}</tbody></table></div>${note('docs/data/eval.json')}`;
    }
    case 'eval-honest': {
      const ev = S.data.eval;
      if (!ev) return '';
      return `<div class="tbl-wrap" tabindex="0" role="region" aria-label="${esc(t('eval.honestTitle'))}"><table class="data"><thead><tr><th scope="col">${esc(t('eval.archetype'))}</th><th scope="col" class="num">${esc(t('eval.matches'))}</th><th scope="col" class="num">${esc(t('eval.fp'))}</th><th scope="col" class="num">${esc(t('eval.anyFp'))}</th></tr></thead><tbody>${ev.honest
        .map((h) => `<tr><th scope="row">${esc(t('arch.' + h.archetype, h.archetype))}</th><td class="num">${h.player_matches}</td><td class="num">${h.fp_per_1000}</td><td class="num">${h.any_flag_per_1000}</td></tr>`)
        .join('')}</tbody></table></div>${note('docs/data/eval.json')}`;
    }
    case 'model-features': {
      const ev = S.data.eval;
      if (!ev || !ev.model) return '';
      return `<div class="tbl-wrap" tabindex="0" role="region" aria-label="${esc(t('docs.featuresTable'))}"><table class="opts compact"><thead><tr><th scope="col">${esc(t('docs.option'))}</th><th scope="col" class="num">${esc(t('docs.importance'))}</th><th scope="col" class="num">${esc(t('docs.weight'))}</th></tr></thead><tbody>${ev.model.importances
        .map((f) => `<tr><td><code>${esc(f.feature)}</code></td><td class="num">${f.importance}</td><td class="num">${f.weight > 0 ? '+' : ''}${f.weight}</td></tr>`)
        .join('')}</tbody></table></div>${note('docs/data/eval.json')}`;
    }
    case 'model-numbers': {
      const ev = S.data.eval;
      if (!ev || !ev.model) return '';
      const tr = ev.model.training;
      const me = S.data.mlEval;
      let seq = '';
      if (me) {
        const auc = me.auc ?? (me.roc && (Array.isArray(me.roc) ? me.roc[0] && me.roc[0].auc : me.roc.auc));
        seq = `<li><b>aim.seq</b>: ${auc != null ? `AUC ${auc}` : ''} <span class="muted">(docs/data/ml-eval.json)</span></li>`;
      }
      return `<ul class="facts"><li><b>${esc(ev.model.name)} v${ev.model.version}</b>: ${esc(t('docs.modelKind', undefined, { n: ev.model.features.length }))}</li><li>${esc(t('docs.modelAuc', undefined, { test: tr.logistic_test_auc, train: tr.logistic_train_auc, stumps: tr.stump_test_auc }))}</li><li>${esc(t('docs.modelSamples', undefined, { tc: tr.train_samples.cheaters, th: tr.train_samples.honest, sc: tr.test_samples.cheaters, sh: tr.test_samples.honest }))}</li><li>${esc(t('docs.modelOver', undefined, { oc: tr.test_over_threshold.cheaters, sc: tr.test_samples.cheaters, oh: tr.test_over_threshold.honest, sh: tr.test_samples.honest }))}</li>${seq}</ul>${note('docs/data/eval.json')}`;
    }
    case 'seq-fp': {
      const html = seqFpTable({ S, t });
      return html ? html + note('docs/data/ml-eval.json') : '';
    }
    case 'example-config': {
      const c = S.data.configExample;
      if (!c) return '';
      return S.codeWindow(t, c, 'toml', 'valkyr.toml');
    }
    case 'struct': {
      // @gen struct <file> <Struct>: fields with docs, no defaults.
      const fields = structFields(src(args._[0]), args._[1]) || [];
      return `<div class="tbl-wrap" tabindex="0" role="region" aria-label="${esc(args._[1])}"><table class="opts"><thead><tr><th scope="col">${esc(t('api.field'))}</th><th scope="col">${esc(t('docs.type'))}</th><th scope="col">${esc(t('docs.description'))}</th></tr></thead><tbody>${fields
        .map((f) => `<tr><td><code>${esc(f.name)}</code></td><td><code>${esc(f.type)}</code></td><td>${inline(f.doc)}</td></tr>`)
        .join('')}</tbody></table></div>${note(`${args._[0]} (${args._[1]})`)}`;
    }
    case 'cli': {
      const m = src(SERVER + 'cli.rs').match(/pub const USAGE: &str = "([\s\S]*?)";/);
      if (!m) return '';
      return S.codeWindow(t, m[1].replace(/\\"/g, '"').replace(/\\n/g, '\n'), 'text', 'valkyr help');
    }
    case 'api': {
      if (!S.data.openapi) return `<p class="muted">docs/openapi.json</p>`;
      const api = createApi(S.data.openapi);
      const { html, toc } = api.reference(t, (tabs, title) => S.codeTabs(t, tabs, title, title));
      env.hooks.extraToc.push(...toc.filter((x) => x.level === 2));
      return `<div class="api-ref">${html}</div>${note('docs/openapi.json')}`;
    }
    case 'webhook-verify': {
      return S.codeTabs(
        t,
        [
          { label: 'Node', lang: 'js', code: S.read('site/snippets/webhook-verify.js') },
          { label: 'Python', lang: 'python', code: S.read('site/snippets/webhook-verify.py') },
          { label: 'Go', lang: 'go', code: S.read('site/snippets/webhook-verify.go') },
          { label: 'C#', lang: 'csharp', code: S.read('site/snippets/webhook-verify.cs') },
        ],
        '',
        t('code.webhook'),
      );
    }
    case 'webhook-example': {
      const spec = S.data.openapi;
      if (!spec || !spec.webhooks) return '';
      const api = createApi(spec);
      const kind = args._[0] || 'verdict';
      const op = spec.webhooks[kind] && (spec.webhooks[kind].post || Object.values(spec.webhooks[kind])[0]);
      const body = op && op.requestBody && op.requestBody.content['application/json'];
      if (!body) return '';
      const ex = body.example !== undefined ? body.example : api.example(body.schema);
      return S.codeWindow(t, JSON.stringify(ex, null, 2), 'json', `${kind}.json`);
    }
    case 'games': {
      return `<ul class="game-links">${games.map((g) => `<li><a href="${docsRoot}games/${g.slug}.html">${esc(localized(g.name, L.code))}</a> <span class="muted">${esc(localized(g.method, L.code))}</span></li>`).join('')}</ul>`;
    }
    case 'downloads': {
      const { assets } = S.data.release;
      return `<div class="tbl-wrap" tabindex="0" role="region" aria-label="${esc(t('dl.others'))}"><table class="opts compact"><thead><tr><th scope="col">${esc(t('dl.pick'))}</th><th scope="col">${esc(t('dl.archive'))}</th></tr></thead><tbody>${assets
        .map((a) => `<tr><td>${esc(t('dl.os.' + a.os, a.os))} ${esc(a.arch)}</td><td><a href="${a.url}"><code>${esc(a.name)}</code></a></td></tr>`)
        .join('')}</tbody></table></div>`;
    }
    default:
      throw new Error(`unknown @gen ${name}`);
  }
}

function gamePage(S, t, L, g, hooks) {
  const parts = [];
  const toc = [];
  const loc = (v) => localized(v, L.code);
  // Brace groups in bridge text ({regex, type}) become code so Voodoo.js leaves them alone.
  const codeBraces = (s) => String(s || '').split(/(`[^`]*`)/).map((part, i) => (i % 2 ? part : part.replace(/\{[^{}]*\}/g, (m) => '`' + m + '`'))).join('');
  const il = (s) => inline(codeBraces(s), hooks.link);
  const repo = g.repo || S.REPO;
  const h2 = (id, key) => {
    toc.push({ level: 2, id, text: t(key) });
    return `<h2 id="${id}">${esc(t(key))}<a class="anchor" href="#${id}" aria-hidden="true" tabindex="-1">#</a></h2>`;
  };
  const statusLabel = loc((S.integrationStatuses || {})[g.status]) || t('integ.status.' + g.status, g.status);
  parts.push(`<div class="game-facts"><dl>
<div><dt>${esc(t('integ.method'))}</dt><dd>${esc(loc(g.method))}</dd></div>
<div><dt>${esc(t('docs.guideStatus'))}</dt><dd><span class="vk-status ${g.status === 'stable' || g.status === 'tested' ? 'ok' : g.status === 'checked' ? 'mid' : 'soon'}">${esc(statusLabel)}</span></dd></div>
${g.tags && g.tags.length ? `<div><dt>${esc(t('docs.frameworks'))}</dt><dd>${g.tags.map((e) => `<span class="tagchip">${esc(e)}</span>`).join(' ')}</dd></div>` : ''}
${g.events.length ? `<div><dt>${esc(t('integ.events'))}</dt><dd>${g.events.map((e) => `<code>${esc(e)}</code>`).join(' ')}</dd></div>` : ''}
${g.actions.length ? `<div><dt>${esc(t('integ.actions'))}</dt><dd>${g.actions.map((e) => `<code>${esc(e)}</code>`).join(' ')}</dd></div>` : ''}
${g.source ? `<div><dt>${esc(t('docs.guideFrom'))}</dt><dd><a href="${repo}/tree/main/${esc(g.source)}"><code>${esc(g.source)}</code></a></dd></div>` : ''}
</dl></div>`);
  const summary = loc(g.summary);
  if (summary) parts.push(`<p class="doc-lead2">${il(summary)}</p>`);
  const guide = g.guide && (g.guide[L.code] || g.guide.en);
  const list = (items, ordered) => `<${ordered ? 'ol class="steps-list"' : 'ul class="ticks-list"'}>${items.map((s) => `<li>${il(typeof s === 'string' ? s : s.text || '')}${s && s.code ? S.codeWindow(t, s.code, s.lang || 'bash') : ''}</li>`).join('')}</${ordered ? 'ol' : 'ul'}>`;
  if (guide) {
    if (guide.prerequisites && guide.prerequisites.length) parts.push(h2('requirements', 'docs.prereq') + list(guide.prerequisites));
    const steps = [...(guide.download || []), ...(guide.install || [])];
    if (steps.length) parts.push(h2('install', 'docs.install') + list(steps, true));
    const c = guide.configure;
    if (c && c.options && c.options.length) {
      parts.push(`${h2('configure', 'docs.configure')}${c.file ? `<p>${esc(t('docs.cfgFile'))}: <code>${esc(c.file)}</code></p>` : ''}<div class="tbl-wrap" tabindex="0" role="region" aria-label="${esc(t('docs.configure'))}"><table class="opts"><thead><tr><th scope="col">${esc(t('docs.option'))}</th><th scope="col">${esc(t('docs.default'))}</th><th scope="col">${esc(t('docs.description'))}</th></tr></thead><tbody>${c.options
        .map((o) => `<tr><td><code>${esc(o.key)}</code></td><td><code>${esc(o.default)}</code></td><td>${il(o.meaning)}</td></tr>`)
        .join('')}</tbody></table></div>`);
    }
    if (guide.verify && guide.verify.length) parts.push(h2('verify', 'docs.verify') + list(guide.verify, true));
    if (guide.problems && guide.problems.length) parts.push(h2('problems', 'docs.problems') + `<div class="problems">${guide.problems.map((p) => `<div class="problem"><p class="pq">${S.icon('triangle-alert', 16)}<b>${il(p.problem)}</b></p><p>${il(p.fix)}</p></div>`).join('')}</div>`);
    if (guide.limits && guide.limits.length) parts.push(h2('limits', 'docs.limits') + list(guide.limits));
  } else {
    const steps = loc(g.install);
    if (Array.isArray(steps) && steps.length) parts.push(h2('install', 'docs.install') + list(steps, true));
    const conf = loc(g.configure);
    if (conf) {
      const r = render(typeof conf === 'string' ? conf : conf.join('\n'), hooks);
      parts.push(h2('configure', 'docs.configure') + r.html);
    }
    if (g.readme && !(Array.isArray(steps) && steps.length)) {
      const body = g.readme.replace(/^#\s+.*\n/, '').replace(/^(#+)\s/gm, (m, h) => `${h.length === 1 ? '##' : h} `);
      const r = render(body, hooks);
      parts.push(`<div class="readme"${L.code !== 'en' ? ' lang="en"' : ''}>${r.html}</div>`);
      toc.push(...r.toc);
    }
  }
  parts.push(`<p class="tm-note">${esc(t('integ.trademark'))}</p>`);
  return { html: parts.join('\n'), toc };
}
