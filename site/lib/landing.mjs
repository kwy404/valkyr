// The landing page, one per language. Section order and layout live here;
// every visible string comes from site/i18n through t(). Data driven parts
// read docs/data/*.json, docs/openapi.json, docs/integrations-site.json and
// the release workflow at build time and degrade when a file is missing.
import { escHtml as esc } from './md.mjs';
import { renderPage } from './page.mjs';
import { createApi } from './openapi.mjs';
import { realtime, aimScope, seqExplainer, storage, banRail, screens, mlReplay, seqFpTable, installerShots } from './landing2.mjs';
import { integrationList, localized, categoryNames, statusNames } from './integrations.mjs';
import { fit } from './art.mjs';

const pct = (x) => `${(x * 100).toFixed(x === 1 || x === 0 ? 0 : 1)}%`;
const num = (x, d = 1) => (Number.isInteger(x) ? String(x) : x.toFixed(d));

export function buildLanding(S, put) {
  for (const L of S.LANGS) {
    const t = S.translator(L.code);
    const ctx = { S, t, L, base: L.dir ? '../' : '', home: '', docs: 'docs/' };
    const main = [hero(ctx), radar(ctx), how(ctx), tiers(ctx), realtime(ctx, sec), detect(ctx), ml(ctx), evaluation(ctx), why(ctx), enforce(ctx), storage(ctx, sec), integrations(ctx), downloads(ctx), apps(ctx), code(ctx), faq(ctx), cta(ctx)].join('\n');
    const faqItems = faqKeys(t).map((k) => ({ '@type': 'Question', name: t(`faq.q${k}`), acceptedAnswer: { '@type': 'Answer', text: t(`faq.a${k}`) } }));
    renderPage(S, put, {
      lang: L.code,
      path: '',
      title: t('meta.title'),
      description: t('meta.description'),
      bodyClass: 'page-home',
      main,
      jsonld: [
        {
          '@context': 'https://schema.org',
          '@type': 'SoftwareSourceCode',
          name: 'valkyr',
          description: t('meta.description'),
          url: S.SITE + L.dir,
          codeRepository: S.REPO,
          programmingLanguage: ['Rust', 'C', 'C++', 'C#', 'GDScript'],
          license: ['https://opensource.org/licenses/MIT', 'https://www.apache.org/licenses/LICENSE-2.0'],
          author: { '@type': 'Person', name: 'Alexandre Kohler', url: 'https://github.com/kwy404' },
          inLanguage: L.hreflang,
          image: S.SITE + 'og.png',
        },
        { '@context': 'https://schema.org', '@type': 'FAQPage', inLanguage: L.hreflang, mainEntity: faqItems },
      ],
    });
  }
}

function sec(ctx, id, prefix, body, cls = '') {
  const { t } = ctx;
  return `<section id="${id}" class="sec ${cls}" aria-labelledby="${id}-title">
<div class="wrap">
<header class="sec-head reveal"><p class="eyebrow"><span class="eb-mark" aria-hidden="true"></span>${t(prefix + '.eyebrow')}</p><h2 id="${id}-title" class="sec-title">${t(prefix + '.title')}</h2><p class="sec-lead">${t(prefix + '.lead', undefined, ctx.leadVars)}</p></header>
${body}
</div>
</section>`;
}

const actionKey = (a) => `action.${a}`;

// Engine summaries in demo.json are English. Each known rule is parsed back
// into its numbers and rendered from a translated template; unknown rules
// keep the engine text.
const SUMMARY_RE = {
  'movement.teleport': /^moved ([\d.]+) m in one update \(([\d.]+) ms\)/,
  'network.timescale': /^client clock runs ([\d.]+)% faster than the server clock over ([\d.]+) s/,
  'aim.snap': /^(\d+) hits within ([\d.]+) s came right after a rotation of ([\d.]+)\+ deg/,
  'aim.model': /^aim model (\S+) scores ([\d.]+); top factors: (.+)$/,
};
const summaryOf = (t, v) => {
  const m = SUMMARY_RE[v.rule] && String(v.summary).match(SUMMARY_RE[v.rule]);
  return m ? t('verdict.' + v.rule, v.summary, { a: m[1], b: m[2], c: m[3] }) : v.summary;
};

// ---------------------------------------------------------------- hero

function hero(ctx) {
  const { S, t } = ctx;
  const { icon } = S;
  const demo = S.data.demo;
  const ev = S.data.eval;
  let card = '';
  if (demo && demo.verdicts && demo.verdicts.length) {
    const v = [...demo.verdicts].reverse().find((x) => x.action !== 'None' && x.action !== 'Log') || demo.verdicts[demo.verdicts.length - 1];
    const e = v.evidence.find((x) => x.limit != null) || v.evidence[0];
    card = `<div class="float-card fc-verdict" aria-hidden="true">
<div class="fc-top"><span class="dot-live"></span><span>${esc(t('hero.cardLabel'))}</span><span class="fc-time">t = ${num(v.t)} s</span></div>
<p class="fc-rule"><code>${esc(v.rule)}</code></p>
<p class="fc-sum">${esc(summaryOf(t, v))}</p>
${e ? `<div class="fc-ev"><span>${esc(e.name)}</span><b>${num(e.observed, 2)} ${esc(e.unit)}</b>${e.limit != null ? `<span class="fc-lim">/ ${num(e.limit, 2)}</span>` : ''}</div>` : ''}
<div class="fc-foot"><span>${esc(t('hero.cardTrust'))} <b>${num(v.trust)}</b></span><span class="pill act-${v.action.toLowerCase()}">${esc(t(actionKey(v.action)))}</span></div>
</div>
<div class="float-card fc-trust" aria-hidden="true"><div class="ring-meter" style="--p:${Math.round(100 - v.trust)}"><span>${Math.round(v.probability * 100)}%</span></div><div><b>${esc(t('radar.probability'))}</b><small>${esc(t('radar.player', undefined, { id: v.player }))}</small></div></div>`;
  }
  const allHonest = ev && ev.honest.find((h) => h.archetype === 'all');
  const stats = [];
  if (allHonest) {
    if (allHonest.fp_per_1000 === 0) stats.push([allHonest.player_matches, t('hero.stat1')]);
    else stats.push([allHonest.fp_per_1000, t('hero.stat1b', 'Review false positives per 1000 honest player matches')]);
  }
  if (ev) stats.push([ev.cheats.length, t('hero.stat2')]);
  stats.push([3, t('hero.stat3')]);
  return `<section class="vk-hero" aria-labelledby="hero-title">
<div class="hero-bg" aria-hidden="true"><div class="aurora"></div><div class="hud-grid"></div><div class="scan"></div><div class="grain"></div></div>
<div class="wrap hero-grid">
<div class="hero-copy">
<p class="eyebrow hero-eyebrow"><span class="eb-mark" aria-hidden="true"></span>${esc(t('hero.eyebrow'))}</p>
<h1 id="hero-title" class="hero-title"><span class="h1a">${esc(t('hero.titleA'))}</span> <span class="h1b">${esc(t('hero.titleB'))}</span></h1>
<p class="hero-sub">${esc(t('hero.sub'))}</p>
<p class="hero-lead">${t('hero.lead')}</p>
<div class="hero-ctas">
<a class="btn-vk btn-primary-vk" href="${ctx.docs}quick-start.html">${esc(t('hero.ctaPrimary'))}${icon('arrow-right', 18)}</a>
<a class="btn-vk btn-ghost-vk" href="#download">${icon('download', 18)}${esc(t('hero.ctaSecondary'))}</a>
</div>
<div class="install-pill" v-data="copier()">
<span class="ip-label">${esc(t('hero.installLabel'))}</span>
<code><span class="ip-prompt" aria-hidden="true">$</span> cargo add valkyr-core</code>
<button type="button" class="copybtn" data-text="cargo add valkyr-core" @click="copy($event)" :class="{ 'is-done': done }" aria-label="${esc(t('copy.copy'))}: cargo add valkyr-core"><span class="copy-idle">${icon('copy', 16)}</span><span class="copy-done">${icon('check', 16)}</span><span class="copy-text" aria-live="polite" v-text="done ? '${esc(t('copy.copied'))}' : ''"></span></button>
</div>
</div>
<div class="hero-visual">
${S.art.heroScene({ server: t('hero.hudServer'), serverSub: t('hero.hudServerSub'), client: t('hero.hudClient'), clientSub: t('hero.hudClientSub'), kernel: t('hero.hudKernel'), kernelSub: t('hero.hudKernelSub') })}
${card}
</div>
</div>
<div class="wrap hero-stats">
${stats.map(([n, label]) => `<div class="vk-stat reveal"><b data-count="${n}">${n}</b><span>${esc(label)}</span></div>`).join('')}
</div>
</section>`;
}

// ---------------------------------------------------------------- radar

function radar(ctx) {
  const { S, t } = ctx;
  const { icon } = S;
  const demo = S.data.demo;
  if (!demo) return '';
  const rects = demo.arena.colliders
    .map(([x0, z0, x1, z1, h]) => `<rect x="${Math.min(x0, x1)}" y="${-Math.max(z0, z1)}" width="${Math.abs(x1 - x0)}" height="${Math.abs(z1 - z0)}" class="${h <= 1.2 ? 'low' : h >= 5 ? 'outer' : 'wall'}"/>`)
    .join('');
  const occ = (demo.arena.occluders || []).map(([x0, z0, x1, z1]) => `<rect x="${Math.min(x0, x1)}" y="${-Math.max(z0, z1)}" width="${Math.abs(x1 - x0)}" height="${Math.abs(z1 - z0)}" class="hedge"/>`).join('');
  let grid = '';
  for (let k = -32; k <= 32; k += 8) grid += `<path d="M${k} -33 V33 M-33 ${k} H33"/>`;
  const players = demo.players
    .map((p, i) => {
      const f = demo.frames[i][0];
      const cheat = !p.role.startsWith('honest');
            return `<g class="pl ${cheat ? 'cheat' : 'honest'} team${p.team}" data-i="${i}" transform="translate(${f[1]} ${-f[2]})"><path class="cone" d="M0 0 L-2.17 -4.5 L2.17 -4.5 Z" transform="rotate(${f[3].toFixed(1)})"/><circle class="halo" r="2.4"/><circle class="body" r="1.05"/><text class="pid" y="-2.3">${p.id}</text></g>`;
    })
    .join('');
  const evid = (v) =>
    v.evidence
      .slice(0, 3)
      .map((e) => `<li><span>${esc(e.name)}</span><b>${num(e.observed, 2)}${e.unit && e.unit !== 'feature' ? ` ${esc(e.unit)}` : ''}</b>${e.limit != null ? `<i>${esc(t('radar.limit'))} ${num(e.limit, 2)}</i>` : ''}</li>`)
      .join('');
  const feed = demo.verdicts
    .map((v, k) => {
      const p = demo.players.find((x) => x.id === v.player);
      return `<li class="fv act-${v.action.toLowerCase()}" data-t="${v.t}" data-k="${k}"><div class="fv-head"><span class="fv-time">${num(v.t)} s</span><span class="fv-player">${esc(t('radar.player', undefined, { id: v.player }))}${p ? ` <small>${esc(t('role.' + p.role, p.role))}</small>` : ''}</span><span class="pill act-${v.action.toLowerCase()}">${esc(t(actionKey(v.action)))}</span></div><p class="fv-rule"><code>${esc(v.rule)}</code></p><p class="fv-sum">${esc(summaryOf(t, v))}</p><ul class="fv-ev">${evid(v)}</ul><div class="fv-meta"><span>${esc(t('radar.probability'))} <b>${num(v.probability, 3)}</b></span><span>${esc(t('radar.trust'))} <b>${num(v.trust)}</b></span></div></li>`;
    })
    .join('');
  const roster = demo.players
    .map((p) => `<li class="${p.role.startsWith('honest') ? 'honest' : 'cheat'}"><span class="swatch team${p.team}"></span><b>${p.id}</b><span>${esc(t('role.' + p.role, p.role))}</span><span class="pill act-${p.final_action.toLowerCase()}">${esc(t(actionKey(p.final_action)))}</span></li>`)
    .join('');
  const speeds = [1, 2, 4];
  ctx.leadVars = undefined;
  const body = `<div class="radar reveal" v-data="radar()" v-init="init($el)" data-src="${ctx.base}data/demo.json" data-duration="${demo.duration_s}">
<div class="radar-stage">
<div class="radar-frame">
<svg class="radar-map" viewBox="-35 -35 70 70" role="img" aria-label="${esc(t('radar.title'))}">
<defs><radialGradient id="rd-sweep" cx="0" cy="0" r="1" gradientUnits="objectBoundingBox"><stop offset="0" stop-color="var(--vk-cyan)" stop-opacity=".0"/></radialGradient></defs>
<rect x="-34" y="-34" width="68" height="68" class="floor"/>
<g class="vk-grid">${grid}</g>
<g class="walls">${rects}${occ}</g>
<g class="players">${players}</g>
</svg>
<div class="radar-pops" aria-hidden="true"></div>
<div class="radar-hud" aria-hidden="true"><span class="hud-tl">${icon('radar', 14)} SIM ${esc(String(demo.seed))}</span><span class="hud-tr" v-text="clock">00:00.0</span></div>
</div>
<div class="radar-controls">
<button type="button" class="btn-vk btn-primary-vk btn-sm" @click="toggle()" :aria-pressed="String(playing)" aria-pressed="false"><span v-show="!playing">${icon('play', 16)}</span><span v-show="playing" style="display:none">${icon('pause', 16)}</span><span v-text="playing ? '${esc(t('radar.pause'))}' : '${esc(t('radar.play'))}'">${esc(t('radar.play'))}</span></button>
<button type="button" class="iconbtn" @click="restart()" aria-label="${esc(t('radar.restart'))}">${icon('rotate-ccw', 16)}</button>
<div class="slider" role="slider" tabindex="0" aria-label="${esc(t('radar.scrub'))}" aria-valuemin="0" aria-valuemax="${demo.duration_s}" aria-valuenow="0" :aria-valuenow="Math.round(t)" :aria-valuetext="clock" @keydown="sliderKey($event)" @pointerdown="sliderDown($event)"><div class="slider-track"><div class="slider-fill" :style="{ width: (t / duration * 100) + '%' }"></div>${demo.verdicts.map((v) => `<i class="tick act-${v.action.toLowerCase()}" style="left:${((v.t / demo.duration_s) * 100).toFixed(2)}%"></i>`).join('')}</div><div class="slider-thumb" :style="{ left: (t / duration * 100) + '%' }"></div></div>
<div class="seg" role="radiogroup" aria-label="${esc(t('radar.speed'))}" @keydown="segKey($event)">${speeds.map((s, k) => `<button type="button" role="radio" aria-checked="${k === 0}" :aria-checked="String(speed === ${s})" tabindex="${k === 0 ? 0 : -1}" :tabindex="speed === ${s} ? 0 : -1" data-v="${s}" @click="speed = ${s}">${s}x</button>`).join('')}</div>
</div>
</div>
<aside class="radar-side" aria-label="${esc(t('radar.feed'))}">
<h3>${icon('activity', 18)}${esc(t('radar.feed'))}</h3>
<ol class="feed">${feed}</ol>
<div class="roster" v-data="{ open: false }"><button type="button" class="roster-btn" aria-expanded="false" aria-controls="roster-list" :aria-expanded="String(open)" @click="open = !open"><span>${esc(t('radar.final'))}</span>${icon('chevron-down', 16)}</button><ul id="roster-list" hidden :hidden="!open">${roster}</ul></div>
</aside>
<p class="radar-note">${icon('info', 14)}${esc(t('radar.recorded', undefined, { seed: demo.seed, seconds: demo.duration_s, players: demo.players.length }))}</p>
<div class="radar-legend" aria-hidden="true"><span><i class="vk-lg honest"></i>${esc(t('radar.legendHonest'))}</span><span><i class="vk-lg cheat"></i>${esc(t('radar.legendCheat'))}</span><span><i class="vk-lg wall"></i>${esc(t('radar.legendWall'))}</span></div>
</div>`;
  return sec(ctx, 'radar', 'radar', body, 'sec-radar');
}

// ---------------------------------------------------------------- how

function how(ctx) {
  const { S, t } = ctx;
  const { icon } = S;
  const box = (x, y, w, h, title, sub, cls = '') => `<g class="node ${cls}" transform="translate(${x} ${y})"><path d="M10 0 H${w} V${h - 10} L${w - 10} ${h} H0 V10 Z" class="node-bg"/><path d="M0 10 L10 0" class="node-cut"/><text x="18" y="${h / 2 - 4}" class="nt"${fit(title, 20, w - 28, true)}>${esc(title)}</text>${sub ? `<text x="18" y="${h / 2 + 18}" class="ns"${fit(sub, 13, w - 28)}>${esc(sub)}</text>` : ''}</g>`;
  const dets = [1, 2, 3, 4, 5, 6].map((k) => {
    const col = (k - 1) % 2;
    const row = Math.floor((k - 1) / 2);
    return `<g transform="translate(${300 + col * 136} ${150 + row * 46})"><rect width="124" height="34" rx="4" class="vk-chip"/><text x="62" y="22" text-anchor="middle" class="ct">${esc(t('how.det' + k))}</text></g>`;
  });
  const flow = (id, d) => `<path id="${id}" d="${d}" class="wire"/><circle r="4" class="flow-dot"><animateMotion dur="2.6s" repeatCount="indefinite" rotate="auto"><mpath href="#${id}"/></animateMotion></circle>`;
  const svg = `<svg class="arch" viewBox="0 0 1100 520" role="img" aria-labelledby="arch-t"><title id="arch-t">${esc(t('how.title'))}</title>
${flow('w1', 'M210 175 H280')}${flow('w2', 'M580 175 H650')}${flow('w3', 'M820 175 H890')}
<path d="M980 230 V292 M980 292 V352 M980 352 V412" class="wire"/><path d="M900 230 L900 260" class="wire faint"/>
<path id="w5" d="M210 425 H240 Q260 425 260 405 V330 Q260 310 280 310" class="wire dashed"/>
<path d="M870 435 H250 Q240 435 240 440 V495 H120 V230" class="wire faint return"/>
<text x="232" y="160" class="wl">${esc(t('how.events'))}</text>
<text x="282" y="300" class="wl vk-hint">${esc(t('how.hints'))}</text>
${box(30, 120, 180, 110, t('how.gameServer'), t('how.gameServerSub'), 'n-game')}
<g class="node n-engine" transform="translate(280 60)"><path d="M14 0 H300 V216 L286 230 H0 V14 Z" class="node-bg"/><path d="M0 14 L14 0" class="node-cut"/><text x="20" y="36" class="nt">${esc(t('how.engine'))}</text><text x="20" y="60" class="ns">${esc(t('how.engineSub'))}</text></g>
${dets.join('')}
${box(650, 120, 170, 110, t('how.ledger'), t('how.ledgerSub'), 'n-ledger')}
${box(890, 120, 180, 110, t('how.verdicts'), t('how.verdictsSub'), 'n-verdict')}
${box(870, 270, 200, 44, t('how.webhooks'), '', 'n-out')}
${box(870, 330, 200, 44, t('how.actions'), '', 'n-out')}
${box(870, 390, 200, 44, t('how.jury'), '', 'n-out')}
${box(30, 380, 180, 90, t('how.client'), t('how.clientSub'), 'n-client')}
</svg>`;
  const mobile = `<ol class="arch-list">${[
    ['server', t('how.gameServer'), t('how.gameServerSub')],
    ['arrow-right', t('how.events'), t('how.eventsSub')],
    ['cpu', t('how.engine'), [1, 2, 3, 4, 5, 6].map((k) => t('how.det' + k)).join(', ')],
    ['scale', t('how.ledger'), t('how.ledgerSub')],
    ['flag', t('how.verdicts'), t('how.verdictsSub')],
    ['bell', `${t('how.webhooks')}, ${t('how.actions')}, ${t('how.jury')}`, ''],
    ['monitor', t('how.client'), `${t('how.clientSub')}: ${t('how.hints')}`],
  ]
    .map(([ic, a, b]) => `<li><span class="al-ic">${S.icon(ic === 'scale' ? 'layers' : ic, 18)}</span><div><b>${esc(a)}</b>${b ? `<span>${esc(b)}</span>` : ''}</div></li>`)
    .join('')}</ol>`;
  const steps = [1, 2, 3, 4]
    .map((k) => `<article class="step-card reveal" style="--i:${k}"><span class="step-n">0${k}</span><h3>${esc(t(`how.step${k}t`))}</h3><p>${esc(t(`how.step${k}`))}</p></article>`)
    .join('');
  void icon;
  return sec(ctx, 'how', 'how', `<div class="arch-wrap reveal">${svg}${mobile}</div><div class="vk-steps">${steps}</div>`, 'sec-alt');
}

// ---------------------------------------------------------------- tiers

function tiers(ctx) {
  const { S, t } = ctx;
  const { icon, art } = S;
  const card = (k, illo, cls) => `<article class="tier-card ${cls} reveal" style="--i:${k}">
<div class="tier-art">${illo}</div>
<p class="tier-tag">${esc(t(`tiers.t${k}tag`))}</p>
<h3>${esc(t(`tiers.t${k}`))}</h3>
<p>${esc(t(`tiers.t${k}body`))}</p>
<ul class="ticks">${['a', 'b', 'c'].map((x) => `<li>${icon('check', 16)}<span>${esc(t(`tiers.t${k}${x}`))}</span></li>`).join('')}</ul>
</article>`;
  return sec(ctx, 'tiers', 'tiers', `<div class="tier-grid">${card(1, art.tierServerArt(), 'main')}${card(2, art.tierClientArt(), '')}${card(3, art.tierKernelArt(), 'optin')}</div><p class="tier-note reveal">${icon('shield-alert', 18)}<span>${esc(t('tiers.note'))}</span></p>`);
}

// ---------------------------------------------------------------- detection visuals

function detect(ctx) {
  const { S, t } = ctx;
  const { icon } = S;
  // Aim trace: angle to target over time. Human: delay, flick, overshoot, corrections.
  const human = 'M10 30 L60 30 C80 30 92 110 112 128 C122 137 128 140 136 136 C146 131 150 122 160 124 C170 126 176 130 190 129 L290 129';
  const bot = 'M10 30 L44 30 L46 129 L290 129';
  const aimSvg = `<svg viewBox="0 0 300 160" class="viz" role="img" aria-label="${esc(t('detect.aimHuman'))}, ${esc(t('detect.aimBot'))}">
<path d="M10 10 V150 H295" class="axis"/><text x="292" y="146" text-anchor="end" class="vl">${esc(t('detect.aimAxisT'))}</text><text x="14" y="20" class="vl">${esc(t('detect.aimAxisE'))}</text>
<path d="M10 129 H295" class="target-line"/>
<path d="${human}" class="trace human"/><path d="${bot}" class="trace bot"/>
<circle cx="46" cy="129" r="5" class="snap-dot"/>
</svg><div class="viz-legend"><span><i class="vk-lg human"></i>${esc(t('detect.aimHuman'))}</span><span><i class="vk-lg bot"></i>${esc(t('detect.aimBot'))}</span></div>`;
  const cullSvg = `<svg viewBox="0 0 300 180" class="viz" role="img" aria-label="${esc(t('detect.cullSent'))}, ${esc(t('detect.cullHidden'))}">
<path d="M40 150 L250 40 L290 140 Z" class="cone"/>
<rect x="150" y="70" width="18" height="70" class="wallr"/>
<g transform="translate(40 150)"><circle r="9" class="you"/><text y="26" text-anchor="middle" class="vl">${esc(t('detect.cullYou'))}</text></g>
<g transform="translate(230 70)"><circle r="8" class="seen"/><text x="-14" y="-12" text-anchor="end" class="vl">${esc(t('detect.cullSent'))}</text></g>
<g transform="translate(215 122)" class="ghost"><circle r="8"/><path d="M-11 -11 L11 11 M11 -11 L-11 11"/><text x="-4" y="30" text-anchor="middle" class="vl">${esc(t('detect.cullHidden'))}</text></g>
</svg>`;
  const decoySvg = `<svg viewBox="0 0 300 160" class="viz" aria-hidden="true">
<g class="decoy" transform="translate(190 78)"><circle cy="-30" r="10"/><path d="M-14 -16 H14 L10 30 H-10 Z"/></g>
<g class="xhair" transform="translate(186 62)"><circle r="16"/><path d="M-26 0 H-8 M8 0 H26 M0 -26 V-8 M0 8 V26"/></g>
<path d="M30 120 C80 110 120 80 170 66" class="trace bot"/>
<text x="20" y="150" class="vl">info.decoy</text>
</svg>`;
  const body = `<div class="bento">
<article class="bcard b-wide reveal"><div class="bcard-head"><span class="ictile">${icon('target', 22)}</span><h3>${esc(t('detect.aimTitle'))}</h3></div><p>${esc(t('detect.aimBody'))}</p>${aimSvg}</article>
<article class="bcard b-hero reveal" style="--i:1"><div class="bcard-head"><span class="ictile gold">${icon('eye-off', 22)}</span><h3>${esc(t('detect.cullTitle'))}</h3></div><p>${esc(t('detect.cullBody'))}</p>${cullSvg}</article>
<article class="bcard reveal" style="--i:2"><div class="bcard-head"><span class="ictile">${icon('alien', 22)}</span><h3>${esc(t('detect.decoyTitle'))}</h3></div><p>${esc(t('detect.decoyBody'))}</p>${decoySvg}</article>
<article class="bcard reveal" style="--i:3"><div class="bcard-head"><span class="ictile">${icon('search-scan', 22)}</span><h3>${esc(t('detect.wallTitle'))}</h3></div><p>${esc(t('detect.wallBody'))}</p><a class="more" href="#eval">${esc(t('eval.title'))}${icon('arrow-right', 16)}</a></article>
</div>`;
  return sec(ctx, 'detect', 'detect', body);
}

// ---------------------------------------------------------------- ML

function rocSvg(curves, t) {
  const W = 300;
  const P = 34;
  const x = (f) => P + f * (W - P - 8);
  const y = (v) => W - P - v * (W - P - 8);
  let grid = '';
  for (let k = 0; k <= 4; k++) grid += `<path d="M${x(k / 4)} ${y(0)} V${y(1)} M${x(0)} ${y(k / 4)} H${x(1)}"/><text x="${x(k / 4)}" y="${y(0) + 14}" text-anchor="middle">${k / 4}</text><text x="${x(0) - 6}" y="${y(k / 4) + 4}" text-anchor="end">${k / 4}</text>`;
  const lines = curves
    .map((c, k) => {
      const pts = [[0, 0], ...c.points.map((p) => [p[0], p[1]]), [1, 1]].sort((a, b) => a[0] - b[0] || a[1] - b[1]);
      return `<polyline class="roc-line c${k}" points="${pts.map(([f, tp]) => `${x(f).toFixed(1)},${y(tp).toFixed(1)}`).join(' ')}"/>`;
    })
    .join('');
  return `<svg viewBox="0 0 ${W} ${W}" class="roc" role="img" aria-label="${esc(t('ml.rocTitle'))}"><g class="roc-grid">${grid}</g><path d="M${x(0)} ${y(0)} L${x(1)} ${y(1)}" class="roc-diag"/>${lines}<text x="${x(0.5)}" y="${W - 2}" text-anchor="middle" class="roc-ax">${esc(t('ml.rocFpr'))}</text><text transform="translate(9 ${y(0.5)}) rotate(-90)" text-anchor="middle" class="roc-ax">${esc(t('ml.rocTpr'))}</text></svg>`;
}

/** ROC curves from eval.json and, when present, ml-eval.json. */
function rocCurves(S) {
  const curves = [];
  const ev = S.data.eval;
  if (ev && ev.roc) {
    for (const r of ev.roc) {
      if (r.family === 'info' && !/rules/.test(r.score)) continue;
      curves.push({ name: `${r.family}: ${r.score}`, auc: r.auc, points: r.points_fpr_tpr_threshold || [] });
    }
  }
  const me = S.data.mlEval;
  const ho = me && me.held_out;
  if (ho && ho.player_match && ho.player_match.roc_fpr_tpr_threshold) curves.unshift({ name: 'aim.seq: player match', auc: ho.player_match.auc_aim_vs_honest, points: ho.player_match.roc_fpr_tpr_threshold });
  if (ho && ho.window && ho.window.roc_fpr_tpr_threshold) curves.splice(1, 0, { name: 'aim.seq: window', auc: ho.window.auc_aim_vs_honest, points: ho.window.roc_fpr_tpr_threshold });
  return curves.slice(0, 6);
}

function ml(ctx) {
  const { S, t } = ctx;
  const { icon } = S;
  const ev = S.data.eval;
  const steps = [
    ['activity', 1],
    ['filter', 2],
    ['brain', 3],
    ['gauge', 4],
    ['layers', 5],
    ['shield-check', 6],
    ['users', 7],
  ]
    .map(([ic, k]) => `<li class="pipe-step reveal" style="--i:${k}"><span class="ictile${k === 3 ? ' gold' : ''}">${icon(ic, 20)}</span><b>${esc(t(`ml.p${k}`))}</b><span>${esc(t(`ml.p${k}s`))}</span></li>`)
    .join('');
  // Demo: the precomputed side by side replay when ml-demo.json exists,
  // otherwise one real aim.model flag from the recorded match.
  let demo = '';
  const replay = mlReplay(ctx);
  if (replay) {
    demo = replay;
  } else if (S.data.demo) {
    const v = S.data.demo.verdicts.find((x) => x.rule === 'aim.model');
    if (v) {
      const score = v.evidence.find((e) => e.name === 'probability');
      const factors = v.evidence.filter((e) => /contribution/.test(e.name));
      const maxC = Math.max(...factors.map((f) => Math.abs(+(f.name.match(/contribution ([+-][\d.]+)/) || [0, 0])[1])), 1);
      demo = `<div class="ml-factors panel reveal"><div class="panel-head"><h3>${esc(t('ml.factorsTitle'))}</h3><code>aim.model</code></div>
<p>${esc(t('ml.factorsBody'))}</p>
${score ? `<div class="gauge-row"><div class="gauge"><div class="gauge-fill" style="width:${(score.observed * 100).toFixed(1)}%"></div><div class="gauge-mark" style="left:${(score.limit * 100).toFixed(1)}%"></div></div><span>${esc(t('ml.factorsScore'))} <b>${score.observed}</b> / ${esc(t('ml.factorsLimit'))} ${score.limit}</span></div>` : ''}
<ul class="factor-list">${factors
        .map((f) => {
          const m = f.name.match(/^(\w+) \(contribution ([+-][\d.]+)\)/);
          const c = m ? +m[2] : 0;
          return `<li><code>${esc(m ? m[1] : f.name)}</code><span class="fbar"><i class="${c >= 0 ? 'pos' : 'neg'}" style="width:${((Math.abs(c) / maxC) * 100).toFixed(1)}%"></i></span><b>${c >= 0 ? '+' : ''}${c}</b><small>${num(f.observed, 3)}</small></li>`;
        })
        .join('')}</ul>
<p class="note">${icon('info', 14)}${esc(t('radar.recorded', undefined, { seed: S.data.demo.seed, seconds: S.data.demo.duration_s, players: S.data.demo.players.length }))}</p></div>`;
    }
  }
  const curves = rocCurves(S);
  const roc = curves.length
    ? `<div class="panel roc-panel reveal" style="--i:1"><div class="panel-head"><h3>${esc(t('ml.rocTitle'))}</h3></div>${rocSvg(curves, t)}<ul class="roc-legend">${curves.map((c, k) => `<li><i class="c${k}"></i><span>${esc(c.name)}</span><b>AUC ${num(c.auc, 3)}</b></li>`).join('')}</ul><p class="note">${esc(t('ml.rocNote'))}</p></div>`
    : '';
  let fp = '';
  if (ev && ev.model && ev.model.training) {
    const tr = ev.model.training;
    const allH = ev.honest.find((h) => h.archetype === 'all');
    const rows = [
      [t('ml.fpCheaters'), `${tr.test_over_threshold.cheaters} / ${tr.test_samples.cheaters}`, pct(tr.test_over_threshold.cheaters / tr.test_samples.cheaters)],
      [t('ml.fpHonest'), `${tr.test_over_threshold.honest} / ${tr.test_samples.honest}`, pct(tr.test_over_threshold.honest / tr.test_samples.honest)],
    ];
    if (allH) rows.push([t('ml.fpLedger'), `${Math.round((allH.fp_per_1000 * allH.player_matches) / 1000)} / ${allH.player_matches}`, `${num(allH.fp_per_1000)} / 1000`]);
    const extra = seqFpTable(ctx);
    fp = `<div class="panel fp-panel reveal" style="--i:2"><div class="panel-head"><h3>${esc(t('ml.fpTitle'))}</h3></div><p class="small">${esc(t('ml.fpModel'))}: ${esc(t('ml.fpModelLine', undefined, { n: ev.model.features.length, auc: num(tr.logistic_test_auc, 3), thr: 0.97 }))}</p><div class="tbl-wrap" tabindex="0" role="region" aria-label="${esc(t('ml.fpTitle'))}"><table class="data"><tbody>${rows.map(([a, b, c]) => `<tr><th scope="row">${esc(a)}</th><td class="num">${b}</td><td class="num"><b>${c}</b></td></tr>`).join('')}</tbody></table></div>${extra}</div>`;
  }
  const can = `<div class="cancannot reveal"><div class="cc can"><h3>${icon('eye', 20)}${esc(t('ml.canTitle'))}</h3><ul>${[1, 2, 3, 4].map((k) => `<li>${icon('check', 16)}<span>${esc(t(`ml.can${k}`))}</span></li>`).join('')}</ul></div><div class="cc cannot"><h3>${icon('eye-off', 20)}${esc(t('ml.cannotTitle'))}</h3><ul>${[1, 2, 3, 4].map((k) => `<li>${icon('x', 16)}<span>${esc(t(`ml.cannot${k}`))}</span></li>`).join('')}</ul></div></div>`;
  return sec(ctx, 'ml', 'ml', `<ol class="pipeline">${steps}</ol>${aimScope(ctx)}<div class="ml-split">${seqExplainer(ctx)}${demo}</div><div class="ml-grid">${roc}${fp}</div>${can}`, 'sec-ml');
}

// ---------------------------------------------------------------- evaluation

function evaluation(ctx) {
  const { S, t } = ctx;
  const { icon } = S;
  const ev = S.data.eval;
  if (!ev) return '';
  ctx.leadVars = { matches: ev.matches.mixed, honest: ev.matches.honest_only, players: 10, seconds: ev.match_seconds };
  const topRules = (rules) =>
    Object.entries(rules || {})
      .sort((a, b) => b[1] - a[1])
      .slice(0, 2)
      .map(([r, n]) => `<code>${esc(r)}</code> <small>${n}</small>`)
      .join(' ');
  const rows = ev.cheats
    .map((c) => {
      const d = c.detection_rate;
      const cls = d >= 0.9 ? 'good' : d >= 0.3 ? 'mid' : 'bad';
      return `<tr><th scope="row">${esc(t('cheat.' + c.cheat, c.cheat))}</th><td class="num">${c.matches}</td><td class="bar-cell"><div class="hbar ${cls}"><i style="--w:${(d * 100).toFixed(1)}%"></i></div><b>${pct(d)}</b></td><td class="num">${pct(c.any_flag_rate)}</td><td class="num">${c.median_ttd_s == null ? `<span class="muted">${esc(t('eval.never'))}</span>` : `${num(c.median_ttd_s)} s`}</td><td class="rules">${topRules(c.rules)}</td></tr>`;
    })
    .join('');
  const honest = ev.honest
    .map((h) => `<tr${h.archetype === 'all' ? ' class="total"' : ''}><th scope="row">${esc(t('arch.' + h.archetype, h.archetype))}</th><td class="num">${h.player_matches}</td><td class="num"><b>${num(h.fp_per_1000)}</b></td><td class="num">${num(h.any_flag_per_1000)}</td></tr>`)
    .join('');
  const body = `<div class="panel reveal"><div class="tbl-wrap" tabindex="0" role="region" aria-label="${esc(t('eval.title'))}"><table class="data eval-table"><thead><tr><th scope="col">${esc(t('eval.cheat'))}</th><th scope="col" class="num">${esc(t('eval.matches'))}</th><th scope="col">${esc(t('eval.detection'))}</th><th scope="col" class="num">${esc(t('eval.anyFlag'))}</th><th scope="col" class="num">${esc(t('eval.ttd'))}</th><th scope="col">${esc(t('eval.rules'))}</th></tr></thead><tbody>${rows}</tbody></table></div></div>
<div class="eval-split">
<div class="panel reveal"><h3>${icon('users', 18)}${esc(t('eval.honestTitle'))}</h3><div class="tbl-wrap" tabindex="0" role="region" aria-label="${esc(t('eval.honestTitle'))}"><table class="data"><thead><tr><th scope="col">${esc(t('eval.archetype'))}</th><th scope="col" class="num">${esc(t('eval.matches'))}</th><th scope="col" class="num">${esc(t('eval.fp'))}</th><th scope="col" class="num">${esc(t('eval.anyFp'))}</th></tr></thead><tbody>${honest}</tbody></table></div></div>
<div class="panel hard reveal" style="--i:1"><h3>${icon('triangle-alert', 18)}${esc(t('eval.hardTitle'))}</h3><ul>${[1, 2, 3, 4, 5].map((k) => `<li>${esc(t(`eval.hard${k}`))}</li>`).join('')}</ul>
<p class="small"><b>${esc(t('eval.command'))}:</b> <code>${esc(ev.command)}</code></p><p class="small"><b>${esc(t('eval.machine'))}:</b> ${esc(ev.machine)}</p></div>
</div>`;
  const html = sec(ctx, 'eval', 'eval', body, 'sec-alt');
  ctx.leadVars = undefined;
  return html;
}

// ---------------------------------------------------------------- why

function why(ctx) {
  const { S, t } = ctx;
  const { icon } = S;
  const aud = [
    ['code', 1],
    ['server', 2],
    ['users', 3],
    ['trophy', 4],
    ['layers', 5],
  ]
    .map(([ic, k]) => `<article class="aud reveal${k === 1 ? ' aud-wide' : ''}" style="--i:${k}"><span class="ictile">${icon(ic, 22)}</span><h3>${esc(t(`why.a${k}t`))}</h3><p>${esc(t(`why.a${k}`))}</p></article>`)
    .join('');
  const probs = [1, 2, 3, 4, 5, 6].map((k) => `<li>${icon('check', 16)}<span>${esc(t(`why.prob${k}`))}</span></li>`).join('');
  const cols = ['valkyr', 'kernel', 'serverMl', 'league', 'plugin'];
  const rows = ['cost', 'open', 'privacy', 'kernel', 'platforms', 'setup', 'fp', 'ml', 'authority', 'community', 'api', 'selfhost', 'coverage'];
  const mark = { yes: ['check', t('why.yes')], no: ['x', t('why.no')], partial: ['minus', t('why.partial')] };
  const table = `<div class="tbl-wrap compare-wrap" tabindex="0" role="region" aria-label="${esc(t('why.compareTitle'))}"><table class="vk-compare"><thead><tr><th scope="col"><span class="sr-only">${esc(t('why.compareTitle'))}</span></th>${cols.map((c) => `<th scope="col" class="${c === 'valkyr' ? 'hl' : ''}">${esc(t('why.col.' + c))}</th>`).join('')}</tr></thead><tbody>${rows
    .map((r) => `<tr><th scope="row">${esc(t('why.row.' + r))}</th>${cols
      .map((c) => {
        const [kind, text] = t(`why.cell.${c}.${r}`).split('|');
        const [ic, label] = mark[kind] || mark.partial;
        return `<td class="${c === 'valkyr' ? 'hl' : ''}"><span class="mk mk-${kind}" role="img" aria-label="${esc(label)}">${icon(ic, 14)}</span><span>${esc(text)}</span></td>`;
      })
      .join('')}</tr>`)
    .join('')}</tbody></table></div><p class="note">${esc(t('why.compareNote'))}</p>`;
  const notEnough = `<div class="not-enough reveal"><div><h3>${icon('shield-alert', 20)}${esc(t('why.notEnoughTitle'))}</h3><ul>${[1, 2, 3].map((k) => `<li>${esc(t(`why.notEnough${k}`))}</li>`).join('')}</ul></div><p class="combine">${icon('plug', 18)}<span>${esc(t('why.notEnoughCombine'))}</span></p></div>`;
  const adopt = `<ol class="adopt">${[1, 2, 3].map((k) => `<li class="reveal" style="--i:${k}"><span class="adopt-n">${k}</span><div><b>${esc(t(`why.adopt${k}t`))}</b><p>${esc(t(`why.adopt${k}`))}</p></div></li>`).join('')}</ol>`;
  return sec(
    ctx,
    'why',
    'why',
    `<div class="aud-grid">${aud}</div>
<div class="probs reveal"><h3>${esc(t('why.probTitle'))}</h3><ul class="ticks cols">${probs}</ul></div>
<h3 class="sub-title reveal">${esc(t('why.compareTitle'))}</h3><p class="sub-lead reveal">${esc(t('why.compareLead'))}</p>
<div class="reveal">${table}</div>
${notEnough}
<h3 class="sub-title reveal">${esc(t('why.adoptTitle'))}</h3>${adopt}`,
  );
}

// ---------------------------------------------------------------- enforcement

function enforce(ctx) {
  const { S, t } = ctx;
  const { icon } = S;
  const corpus = JSON.stringify(S.data.openapi || {}) + (S.readOpt('crates/valkyr-server/src/config.rs') || '');
  const items = [
    ['kick', 'door-open', true],
    ['warn', 'bell', /"warn"|\bWarn\b/.test(corpus)],
    ['temp', 'clock', true],
    ['ban', 'ban', true],
    ['shadow', 'users', true],
    ['scopes', 'globe', /scope/i.test(corpus)],
    ['waves', 'zap', /wave/i.test(corpus)],
    ['evidence', 'file-search', true],
    ['appeals', 'scale', /appeal/i.test(corpus)],
    ['jury', 'users', true],
  ];
  const cards = items
    .map(([k, ic, ok], i) => `<article class="enf reveal" style="--i:${i % 5}"><div class="enf-head"><span class="ictile${k === 'ban' ? ' red' : ''}">${icon(ic, 20)}</span><span class="vk-status ${ok ? 'ok' : 'soon'}">${esc(t(ok ? 'enforce.available' : 'enforce.planned'))}</span></div><h3>${esc(t('enforce.' + k))}</h3><p>${esc(t(`enforce.${k}Body`))}</p></article>`)
    .join('');
  return sec(ctx, 'enforce', 'enforce', `${banRail(ctx)}<div class="enf-grid">${cards}</div>`, 'sec-alt');
}

// ---------------------------------------------------------------- integrations

const CAT_ICON = { shooter: 'target', sandbox: 'map', survival: 'map', minecraft: 'box', roleplay: 'users', moba: 'gamepad', generic: 'network', engine: 'code', source: 'cpu', league: 'trophy', sdk: 'package', other: 'puzzle' };

function integrations(ctx) {
  const { S, t } = ctx;
  const { icon } = S;
  const list = integrationList(S);
  const catNames = categoryNames(S);
  const statNames = statusNames(S);
  const catLabel = (c) => localized(catNames[c], ctx.L.code) || t('integ.cat.' + c, c);
  const statLabel = (st) => localized(statNames[st], ctx.L.code) || t('integ.status.' + st, st);
  const cats = [...new Set(list.map((g) => g.category))];
  const allCats = [...new Set(['all', ...cats, 'engine'])];
  const chips = allCats
    .map((c, k) => `<button type="button" role="radio" class="chip-f" data-cat="${c}" aria-checked="${k === 0}" :aria-checked="String(cat === '${c}')" tabindex="${k === 0 ? 0 : -1}" :tabindex="cat === '${c}' ? 0 : -1" @click="cat = '${c}'">${c === 'all' ? esc(t('integ.all')) : esc(catLabel(c))}<small>${c === 'all' ? list.length : list.filter((g) => g.category === c).length || ''}</small></button>`)
    .join('');
  const tile = (g, k) => {
    const name = localized(g.name, ctx.L.code);
    const art = g.illustration && S.readOpt('docs/' + g.illustration.replace(/^\//, '')) !== null ? `<img src="${ctx.base}${esc(g.illustration.replace(/^\//, ''))}" alt="" width="56" height="56" loading="lazy" decoding="async">` : icon(CAT_ICON[g.category] || 'puzzle', 26);
    return `<li class="itile reveal" style="--i:${k % 6}" data-cat="${esc(g.category)}" :hidden="cat !== 'all' && cat !== '${esc(g.category)}'">
<div class="itile-head"><span class="itile-art cat-${esc(g.category)}">${art}</span><div class="itile-title"><h3>${esc(name)}</h3><p class="itile-cat">${esc(catLabel(g.category))}</p></div></div>
<p class="itile-badge"><span class="vk-status ${g.status === 'stable' || g.status === 'tested' ? 'ok' : g.status === 'checked' ? 'mid' : 'soon'}" title="${esc(statLabel(g.status))}">${esc(t('integ.status.' + g.status, g.status))}</span></p>
<p class="itile-method"><b>${esc(t('integ.method'))}:</b> ${esc(localized(g.method, ctx.L.code))}</p>
<p class="itile-fw">${(g.tags || []).slice(0, 7).map((e) => `<span class="tagchip">${esc(e)}</span>`).join('')}</p>
<a class="more" href="${ctx.docs}games/${esc(g.slug)}.html">${esc(t('integ.guide'))}${icon('arrow-right', 16)}<span class="sr-only">: ${esc(name)}</span></a>
</li>`;
  };
  const own = [
    ['unity', 'Unity', 'sdk-csharp'],
    ['unreal', 'Unreal Engine', 'sdk-cpp'],
    ['godot', 'Godot', 'sdk-godot'],
    ['custom', t('code.custom'), 'your-own-game'],
  ]
    .map(([id, name, page], k) => `<li class="itile own reveal" style="--i:${k}" data-cat="engine" :hidden="cat !== 'all' && cat !== 'engine'"><div class="itile-head"><span class="itile-art cat-engine">${icon(id === 'custom' ? 'terminal' : 'code', 26)}</span><div class="itile-title"><h3>${esc(name)}</h3><p class="itile-cat">${esc(t('integ.ownTitle'))}</p></div></div><p class="itile-badge"></p><p class="itile-method">${esc(t('integ.ownLead'))}</p><p class="itile-fw"></p><a class="more" href="${ctx.docs}${page}.html">${esc(t('integ.guide'))}${icon('arrow-right', 16)}<span class="sr-only">: ${esc(name)}</span></a></li>`)
    .join('');
  const body = `<div class="integ" v-data="{ cat: 'all' }">
<div class="chips reveal" role="radiogroup" aria-label="${esc(t('integ.filter'))}" @keydown="chipKey($event)">${chips}</div>
<ul class="itiles">${list.map(tile).join('')}${own}</ul>
<p class="note">${esc(t('integ.trademark'))}</p>
</div>`;
  return sec(ctx, 'integrations', 'integ', body);
}

// ---------------------------------------------------------------- downloads

function downloads(ctx) {
  const { S, t } = ctx;
  const { icon } = S;
  const { assets, docker, hasChecksums } = S.data.release;
  const oses = ['windows', 'macos', 'linux'];
  const osIcon = { windows: 'monitor', macos: 'apple', linux: 'terminal' };
  const hasInstallers = assets.some((a) => a.kind === 'installer');
  const label = (a) => `${a.kind === 'setup' ? esc(t('dl.setupApp')) : a.format === 'tar.gz' ? 'tar.gz' : a.format.toUpperCase()}${a.arch ? ` <small>${a.arch}</small>` : ''}`;
  const groups = oses
    .map((os) => {
      const list = assets.filter((a) => a.os === os);
      if (!list.length) return '';
      return `<div class="dl-os" data-os="${os}" :class="{ sel: os === '${os}' }"><h3>${icon(osIcon[os], 18)}${esc(t('dl.os.' + os))}</h3><ul>${list
        .map((a) => `<li><a href="${a.url}" class="dl-link" data-arch="${a.arch}" data-kind="${a.kind}">${icon(a.kind === 'installer' ? 'package' : 'download', 16)}<span>${label(a)}</span><code>${esc(a.name)}</code></a></li>`)
        .join('')}</ul></div>`;
    })
    .join('');
  const manifest = esc(JSON.stringify(assets.map((a) => ({ n: a.name, os: a.os, arch: a.arch, kind: a.kind, url: a.url }))));
  const osNames = esc(JSON.stringify(Object.fromEntries([...oses, 'unknown'].map((o) => [o, t('dl.os.' + o)]))));
  const primaryLabel = esc(t('dl.primary'));
  const five = [1, 2, 3, 4, 5]
    .map((k) => `<li class="reveal" style="--i:${k}"><span class="five-n">${k}</span><div><b>${esc(t(`dl.five${k}t`))}</b><p>${t(`dl.five${k}`).replace(/(valkyr init|valkyr run|127\.0\.0\.1:7420|GET \/v1\/players\/\{player\}\/verdicts|\[\[webhooks\]\])/g, '<code>$1</code>')}</p></div></li>`)
    .join('');
  const body = `<div class="dl" v-data="downloads()" v-init="init($el)" data-assets="${manifest}" data-os-names="${osNames}" data-primary="${primaryLabel}">
<div class="dl-hero panel reveal">
<div class="dl-main">
<p class="dl-detected" v-text="detectedText">${esc(t('dl.pick'))}</p>
<a class="btn-vk btn-primary-vk btn-lg" :href="primary.url" href="${S.REPO}/releases/latest">${icon('download', 20)}<span v-text="primaryText">${esc(t('dl.others'))}</span></a>
<p class="dl-file" v-show="primaryFile" v-text="primaryFile"></p>
<div class="seg" role="radiogroup" aria-label="${esc(t('dl.pick'))}" @keydown="segKey($event)">${oses.map((o, k) => `<button type="button" role="radio" data-v="${o}" aria-checked="${k === 0}" :aria-checked="String(os === '${o}')" tabindex="${k === 0 ? 0 : -1}" :tabindex="os === '${o}' ? 0 : -1" @click="os = '${o}'">${icon(osIcon[o], 16)}${esc(t('dl.os.' + o))}</button>`).join('')}</div>
</div>
<div class="dl-side">
<p>${icon('shield-check', 18)}<span>${esc(t('dl.checksums'))}</span>${hasChecksums ? ` <a href="${S.REPO}/releases/latest/download/SHA256SUMS"><code>SHA256SUMS</code></a>` : ''}</p>
${hasInstallers ? '' : `<p class="muted">${icon('info', 16)}<span>${esc(t('dl.installersSoon'))}</span></p>`}
<div class="dl-extra"><div><b>${esc(t('dl.cargo'))}</b>${codeLine(S, t, 'cargo add valkyr-core')}</div><div><b>${esc(t('dl.docker'))}</b>${docker ? codeLine(S, t, `docker pull ${docker}`) : `<p class="muted small">${esc(t('dl.dockerSoon'))}</p>`}</div></div>
</div>
</div>
${installerShots(ctx)}
<h3 class="sub-title reveal">${esc(t('dl.others'))}</h3>
<div class="dl-grid reveal">${groups}</div>
</div>
<div class="five">
<h3 class="sub-title reveal">${icon('zap', 22)}${esc(t('dl.fiveTitle'))}</h3>
<div class="five-grid"><ol class="five-list">${five}</ol><div class="reveal">${S.codeWindow(t, S.read('site/snippets/quickstart.sh'), 'bash', 'terminal')}</div></div>
</div>`;
  return sec(ctx, 'download', 'dl', body, 'sec-alt');
}

function codeLine(S, t, text) {
  return `<div class="codeline"><code>${esc(text)}</code>${S.copyButton(t, text)}</div>`;
}

// ---------------------------------------------------------------- apps

function apps(ctx) {
  const { S, t } = ctx;
  const { icon, art } = S;
  const body = `<div class="apps-grid">
<article class="app-card reveal"><div class="app-art tray-art">${art.trayMock(t)}</div><h3>${icon('shield', 20)}${esc(t('apps.trayTitle'))}</h3><p>${esc(t('apps.trayBody'))}</p></article>
<article class="app-card wide reveal" style="--i:1"><h3>${icon('chart-area', 20)}${esc(t('apps.dashTitle'))}</h3><p>${esc(t('apps.dashBody'))}</p><ul class="ticks">${[1, 2, 3, 4].map((k) => `<li>${icon('check', 16)}<span>${esc(t(`apps.dash${k}`))}</span></li>`).join('')}</ul></article>
</div>${screens(ctx) || `<div class="app-art dash-art">${art.dashboardMock(t)}</div><p class="note">${esc(t('apps.mockNote'))}</p>`}`;
  return sec(ctx, 'apps', 'apps', body);
}

// ---------------------------------------------------------------- code

function code(ctx) {
  const { S, t } = ctx;
  const inc = (path, args) => S.includeFile({ _: [path], ...args });
  const engines = [
    { label: t('code.unity'), lang: 'csharp', code: inc('bindings/csharp/ValkyrServerExample.cs', { lines: '53-73' }), title: 'ValkyrServerExample.cs' },
    { label: t('code.unreal'), lang: 'cpp', code: inc('bindings/cpp/example.cpp', { lines: '18-44' }), title: 'example.cpp' },
    { label: t('code.godot'), lang: 'gdscript', code: inc('bindings/godot/README.md', { fence: 'gdscript', block: 1 }), title: 'server.gd' },
    { label: t('code.custom'), lang: 'rust', code: inc('crates/valkyr-core/src/lib.rs', { lines: '21-39', strip: '//! ' }), title: 'main.rs' },
    { label: t('code.http'), lang: 'bash', code: inc('integrations/http-bridge/README.md', { fence: 'sh', block: 1 }), title: 'bridge.sh' },
  ].filter((x) => x.code);
  let apiTabs = [];
  if (S.data.openapi) {
    const api = createApi(S.data.openapi);
    // The curl sample of the telemetry endpoint, the trust read and the action poll.
    const pick = (id) => api.operations().find((o) => o.op.operationId === id);
    const fake = [];
    const capture = (tabs) => {
      fake.push(tabs);
      return '';
    };
    for (const id of ['ingestEvents', 'getTrust', 'pollActions']) {
      const o = pick(id);
      if (!o) continue;
      const spec = { ...S.data.openapi, tags: [{ name: '__' }], paths: { [o.path]: { [o.method]: { ...o.op, tags: ['__'] } } }, webhooks: {} };
      createApi(spec).reference((k, f) => f || k, capture);
      const tabs = fake.pop() || [];
      apiTabs.push({ label: o.op.summary, lang: 'bash', code: tabs[0].code, title: `${o.method.toUpperCase()} ${o.path}` });
    }
  }
  const hook = [
    { label: 'Node', lang: 'js', code: S.read('site/snippets/webhook-verify.js'), title: 'verify.mjs' },
    { label: 'Python', lang: 'python', code: S.read('site/snippets/webhook-verify.py'), title: 'verify.py' },
    { label: 'Go', lang: 'go', code: S.read('site/snippets/webhook-verify.go'), title: 'verify.go' },
    { label: 'C#', lang: 'csharp', code: S.read('site/snippets/webhook-verify.cs'), title: 'ValkyrWebhook.cs' },
  ];
  const body = `<div class="code-grid">
<div class="code-main reveal"><h3 class="code-h">${esc(t('code.engines'))}</h3>${S.codeTabs(t, engines, '', t('code.engines'))}</div>
<div class="code-side">
${apiTabs.length ? `<div class="reveal" style="--i:1"><h3 class="code-h">${esc(t('code.api'))}</h3>${S.codeTabs(t, apiTabs, '', t('code.api'))}</div>` : ''}
<div class="reveal" style="--i:2"><h3 class="code-h">${esc(t('code.webhook'))}</h3>${S.codeTabs(t, hook, '', t('code.webhook'))}</div>
</div>
</div>`;
  return sec(ctx, 'code', 'code', body);
}

// ---------------------------------------------------------------- faq, cta

const faqKeys = (t) => Array.from({ length: 30 }, (_, i) => i + 1).filter((k) => t(`faq.q${k}`, ''));

function faq(ctx) {
  const { S, t } = ctx;
  const { icon } = S;
  const items = faqKeys(t)
    .map(
      (k) => `<div class="faq-item" :class="{ open: open === ${k} }"><h3><button type="button" class="faq-btn" id="faq-b${k}" aria-controls="faq-p${k}" aria-expanded="${k === 1}" :aria-expanded="String(open === ${k})" @click="open = open === ${k} ? 0 : ${k}"><span>${esc(t(`faq.q${k}`))}</span>${icon('chevron-down', 18)}</button></h3><div class="faq-panel" id="faq-p${k}" role="region" aria-labelledby="faq-b${k}"${k === 1 ? '' : ' hidden'} :hidden="open !== ${k}"><p>${esc(t(`faq.a${k}`))}</p></div></div>`,
    )
    .join('');
  return sec(ctx, 'faq', 'faq', `<div class="faq reveal" v-data="{ open: 1 }" @keydown="faqKey($event)">${items}</div>`, 'sec-alt');
}

function cta(ctx) {
  const { S, t } = ctx;
  const { icon, art } = S;
  return `<section class="cta-band" aria-labelledby="cta-title">
<div class="cta-art" aria-hidden="true">${art.horizonArt()}</div>
<div class="wrap cta-inner reveal">
<h2 id="cta-title">${esc(t('cta.title'))}</h2>
<p>${esc(t('cta.body'))}</p>
<div class="hero-ctas"><a class="btn-vk btn-primary-vk btn-lg" href="${ctx.docs}quick-start.html">${esc(t('cta.primary'))}${icon('arrow-right', 18)}</a><a class="btn-vk btn-ghost-vk btn-lg" href="${S.REPO}">${icon('brand-github', 18)}${esc(t('cta.secondary'))}</a></div>
</div>
</section>`;
}
