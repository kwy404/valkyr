// Page shell shared by the landing page and the docs: layout template,
// header with language menu and theme switch, footer, alternates and
// JSON-LD. Template placeholders: {{=var}} page values, {{icon:name}}
// glyphfox icons, {{key}} strings from site/i18n.
import { escHtml, codeBreaks } from './md.mjs';

export function fill(tpl, t, vars, icon) {
  // Strings and icons first, page values last, so inserted content is never re-read.
  return tpl
    .replace(/\{\{icon:([\w-]+)(?::(\d+))?\}\}/g, (_, n, s) => icon(n, s ? +s : 20))
    .replace(/\{\{([a-zA-Z][\w.:-]*)\}\}/g, (_, k) => t(k))
    .replace(/\{\{=(\w+)\}\}/g, (m, k) => (vars[k] !== undefined ? vars[k] : m));
}

const LANG_NAMES = { en: 'English', pt: 'Portugues (Brasil)', es: 'Espanol', ja: 'Nihongo' };

/** Relative prefix from a page to the docs/ root. */
export const baseOf = (rel) => '../'.repeat(rel.split('/').length - 1);

export function header(S, t, lang, path, rel, baseOverride) {
  const { icon, LANGS } = S;
  const base = baseOverride ?? baseOf(rel);
  const L = LANGS.find((l) => l.code === lang);
  const home = `${base}${L.dir}`;
  const homeHref = home || './';
  const isHome = path === '';
  const anchor = (id) => (isHome ? `#${id}` : `${homeHref}#${id}`);
  const links = [
    ['trial', t('nav.trial')],
    ['how', t('nav.how')],
    ['ml', t('nav.ml')],
    ['integrations', t('nav.integrations')],
    ['download', t('nav.download')],
  ];
  const langItems = LANGS.map((l, k) => {
    const href = `${base}${l.dir}${path === '404.html' ? '' : path}` || './';
    const name = S.translator(l.code)('lang.name');
    return `<li role="option" id="lang-opt-${k}" data-href="${href}" data-code="${l.code}" aria-selected="${l.code === lang}" :class="{ active: active === ${k} }" @click="pick(${k})" @mousemove="active = ${k}" lang="${l.hreflang}"><span>${escHtml(name || LANG_NAMES[l.code])}</span>${l.code === lang ? icon('check', 16) : ''}</li>`;
  }).join('');
  return `<header class="site-header" id="top" v-data="navMenu()" :class="{ 'menu-open': open }" @keydown.esc="close()">
<div class="wrap header-row">
<a class="brand" href="${homeHref}" aria-label="valkyr, ${escHtml(t('nav.home'))}">${S.art.lockupSvg(30)}</a>
<nav class="main-nav" aria-label="${escHtml(t('nav.main'))}" id="main-nav">
<ul>${links.map(([id, label]) => `<li><a href="${anchor(id)}" @click="close()">${escHtml(label)}</a></li>`).join('')}<li><a href="${home}docs/" class="${path.startsWith('docs/') ? 'current' : ''}"${path.startsWith('docs/') ? ' aria-current="page"' : ''}>${escHtml(t('nav.docs'))}</a></li></ul>
</nav>
<div class="header-tools">
<a class="iconbtn" href="${S.REPO}" aria-label="${escHtml(t('nav.github'))}">${icon('brand-github', 20)}</a>
<div class="lb" v-data="langMenu(${LANGS.findIndex((l) => l.code === lang)})" @click.outside="close(false)">
<button type="button" class="iconbtn lang-btn" id="lang-btn" aria-haspopup="listbox" aria-controls="lang-list" aria-expanded="false" :aria-expanded="String(open)" @click="toggle()" @keydown="buttonKey($event)"><span class="sr-only">${escHtml(t('nav.language'))}: </span>${icon('globe', 18)}<span class="lang-code" aria-hidden="true">${escHtml(t('lang.short'))}</span></button>
<ul class="lb-list" id="lang-list" role="listbox" tabindex="-1" aria-label="${escHtml(t('nav.language'))}" hidden :hidden="!open" :aria-activedescendant="'lang-opt-' + active" @keydown="listKey($event)">${langItems}</ul>
</div>
<button type="button" class="iconbtn themebtn" role="switch" aria-checked="true" v-data="themeSwitch()" :aria-checked="String(dark)" aria-label="${escHtml(t('nav.theme'))}" @click="toggle()" @themechange="dark = isDark()"><span class="ic-moon">${icon('moon', 18)}</span><span class="ic-sun">${icon('sun', 18)}</span></button>
<button type="button" class="iconbtn menubtn" aria-controls="main-nav" aria-expanded="false" :aria-expanded="String(open)" @click="toggle()"><span class="sr-only" v-text="open ? '${escHtml(t('nav.close'))}' : '${escHtml(t('nav.menu'))}'">${escHtml(t('nav.menu'))}</span>${icon('menu', 20)}</button>
</div>
</div>
</header>`;
}

export function footer(S, t, lang, rel, baseOverride) {
  const { icon, LANGS, REPO } = S;
  const base = baseOverride ?? baseOf(rel);
  const L = LANGS.find((l) => l.code === lang);
  const home = `${base}${L.dir}`;
  const homeHref = home || './';
  const col = (title, items) => `<div class="fcol"><h2>${escHtml(title)}</h2><ul>${items.map(([href, label]) => `<li><a href="${href}">${escHtml(label)}</a></li>`).join('')}</ul></div>`;
  return `<footer class="site-footer">
<div class="wrap footer-grid">
<div class="fbrand"><a class="brand" href="${homeHref}" aria-label="valkyr, ${escHtml(t('nav.home'))}">${S.art.lockupSvg(36)}</a><p>${escHtml(t('footer.tagline'))}</p></div>
${col(t('footer.product'), [
  [`${homeHref}#radar`, t('footer.radar')],
  [`${homeHref}#eval`, t('footer.eval')],
  [`${homeHref}#why`, t('footer.compare')],
  [`${homeHref}#download`, t('footer.download')],
])}
${col(t('footer.docs'), [
  [`${home}docs/quick-start.html`, t('footer.quickstart')],
  [`${home}docs/api.html`, t('footer.api')],
  [`${home}docs/privacy.html`, t('footer.privacy')],
  [`${home}docs/threat-model.html`, t('footer.threat')],
])}
${col(t('footer.project'), [
  [REPO, t('footer.source')],
  [`${REPO}/issues`, t('footer.issues')],
  [`${REPO}/releases`, t('footer.releases')],
  [`${home}docs/changelog.html`, t('footer.changelog')],
])}
</div>
<div class="wrap footer-legal">
<p>${t('footer.license')}</p>
<p class="built">${icon('sparkles', 16)} ${t('footer.builtWith')}</p>
<p class="tm">${escHtml(t('footer.trademark'))}</p>
<p class="langs">${LANGS.map((l) => `<a href="${base}${l.dir}" hreflang="${l.hreflang}" lang="${l.hreflang}">${escHtml(S.translator(l.code)('lang.name'))}</a>`).join('')}</p>
</div>
</footer>`;
}

/**
 * Renders one page in one language and records it for the sitemap.
 * `path` is relative to the language root: '' for home, 'docs/x.html'.
 */
export function renderPage(S, put, o) {
  const { LANGS, SITE } = S;
  const t = S.translator(o.lang);
  const L = LANGS.find((l) => l.code === o.lang);
  const rel = (L.dir + o.path) || 'index.html';
  const relFile = rel.endsWith('/') || rel === '' ? rel + 'index.html' : rel;
  const base = o.base || baseOf(relFile);
  const urlOf = (l) => SITE + l.dir + o.path;
  const alternates = LANGS.map((l) => ({ hreflang: l.hreflang, href: urlOf(l) }));
  alternates.push({ hreflang: 'x-default', href: urlOf(LANGS[0]) });
  const altTags = alternates.map((a) => `<link rel="alternate" hreflang="${a.hreflang}" href="${a.href}">`).join('\n');
  const jsonld = (o.jsonld || []).map((j) => `<script type="application/ld+json">${JSON.stringify(j).replace(/</g, '\\u003c')}</script>`).join('\n');
  const html = fill(
    S.layout,
    t,
    {
      htmlLang: L.hreflang,
      lang: o.lang,
      title: escHtml(o.title),
      description: escHtml(o.description),
      canonical: urlOf(L),
      alternates: altTags,
      ogType: o.ogType || 'website',
      site: SITE,
      base,
      isRoot: o.lang === 'en' && o.path === '' ? 'true' : 'false',
      // Only finished translations get the automatic first visit redirect.
      autoLangs: JSON.stringify(LANGS.filter((l) => l.code !== 'en' && !S.translator(l.code).untranslated).map((l) => l.code)),
      cssHref: S.cssHref(base),
      jsHref: S.jsHref(base),
      jsonld,
      robots: o.noindex ? '<meta name="robots" content="noindex">' : '',
      bodyClass: o.bodyClass || '',
      header: header(S, t, o.lang, o.path, relFile, o.base),
      main: o.main,
      footer: footer(S, t, o.lang, relFile, o.base),
    },
    S.icon,
  );
  put(relFile, breakInlineCode(keepHyphenWords(html)));
  if (!o.noindex) S.pages.push({ loc: urlOf(L), alternates });
  return relFile;
}

/**
 * Gives every inline <code> outside <pre> the same break points as code in
 * Markdown (codeBreaks in md.mjs): tables, option lists and the API pages
 * build their <code> by hand. Code that already has them is left as is.
 */
export function breakInlineCode(html) {
  return html
    .split(/(<(?:pre|script|style|textarea)\b[\s\S]*?<\/(?:pre|script|style|textarea)>)/)
    .map((part, k) =>
      k % 2
        ? part
        : part.replace(/(<code\b[^>]*>)([\s\S]*?)(<\/code>)/g, (m, open, inner, close) =>
            /<wbr>|class="nw"/.test(inner) ? m : open + inner.split(/(<[^>]*>)/).map((x, j) => (j % 2 ? x : codeBreaks(x))).join('') + close,
          ),
    )
    .join('');
}

// Tags whose text is code, hidden or not markup at all: left untouched.
const SKIP = new Set(['pre', 'code', 'script', 'style', 'svg', 'textarea', 'title', 'kbd', 'samp']);

/**
 * Keeps short hyphenated words whole ("anti-cheat", "Counter-Strike",
 * "valkyr-server") by wrapping them in <span class="nw">, so a line never
 * breaks at their hyphen. Only visible text nodes are touched; code, paths
 * and tokens longer than 24 characters keep their normal wrapping.
 */
export function keepHyphenWords(html) {
  // Quoted attribute values may hold '>' (island expressions), so tags are matched quote aware.
  const parts = html.split(/(<(?:[^>"']|"[^"]*"|'[^']*')*>)/);
  let skip = 0;
  for (let i = 0; i < parts.length; i++) {
    const p = parts[i];
    if (p.startsWith('<')) {
      const m = p.match(/^<(\/?)([a-zA-Z][\w-]*)/);
      if (m && SKIP.has(m[2].toLowerCase()) && !p.endsWith('/>')) skip += m[1] ? -1 : 1;
      if (skip < 0) skip = 0;
      continue;
    }
    if (skip || !/[-:/]/.test(p)) continue;
    // Paths such as crates/valkyr-core/src/seq.rs only break after a slash or a dot.
    const paths = p.split(/((?:^|(?<=[\s(]))[A-Za-z][\w.-]*(?:\/[\w.-]+)+(?=[\s),.;:]|$))/);
    parts[i] = paths
      .map((seg, k) => {
        if (k % 2) return /^https?:/.test(seg) ? seg : codeBreaks(seg);
        // Scope tokens such as game:<id> stay whole too. Letters include accents (enviá-la).
        return seg.replace(/[\p{L}\d][\p{L}\d_.']*(?:-[\p{L}\d_.']+)+|\b[a-z]+:&lt;\w+&gt;/gu, (w, at, s) => {
          const before = s[at - 1];
          const after = s[at + w.length];
          if (w.length > 24 || before === '/' || after === '/' || before === '&' || /^[\d.-]+$/.test(w)) return w;
          return `<span class="nw">${w}</span>`;
        });
      })
      .join('');
  }
  return parts.join('');
}
