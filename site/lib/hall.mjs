// The hall of judgement: the landing page hero (the witness over the floor)
// and the live trial, a small simulation of the server weighing evidence and
// letting verdicts fall. Both are drawn by assets/hall.js on a canvas; the
// markup here carries the text, the controls and every string the script
// needs, so the page reads fine before or without the script.
import { escHtml as esc } from './md.mjs';

const ROMAN = [
  [10, 'X'],
  [9, 'IX'],
  [5, 'V'],
  [4, 'IV'],
  [1, 'I'],
];
export function roman(n) {
  let s = '';
  for (const [v, r] of ROMAN) while (n >= v) (s += r), (n -= v);
  return s;
}

/** JSON for a script tag: no '<' can close it early. */
const safeJson = (o) => JSON.stringify(o).replace(/</g, '\\u003c');

/** Hero title: *word* marks the word set in italic. */
const emph = (s) => esc(s).replace(/\*([^*]+)\*/g, '<em>$1</em>');

const CARGO = 'cargo add valkyr-core';

export function hallHero(ctx, stats) {
  const { S, t } = ctx;
  const { icon } = S;
  return `<section class="hh" aria-labelledby="hero-title" data-hall-hero>
<div class="hh-art" aria-hidden="true"><canvas class="hh-canvas"></canvas></div>
<div class="wrap hh-copy">
<p class="hh-kicker">${S.art.markInline()}<span>${esc(t('hero.eyebrow'))}</span></p>
<h1 id="hero-title" class="hh-title"><span class="hh-big">${emph(t('hall.title'))}</span><span class="hh-small">${esc(t('hall.titleSub'))}</span></h1>
<p class="hh-lead">${t('hero.lead')}</p>
<div class="hh-ctas">
<a class="btn-vk btn-primary-vk" href="${ctx.docs}quick-start.html">${esc(t('hero.ctaPrimary'))}${icon('arrow-right', 18)}</a>
<a class="btn-vk btn-ghost-vk" href="#download">${icon('download', 18)}${esc(t('hero.ctaSecondary'))}</a>
</div>
<div class="install-pill" v-data="copier()">
<span class="ip-label">${esc(t('hero.installLabel'))}</span>
<code><span class="ip-prompt" aria-hidden="true">$</span> ${CARGO}</code>
<button type="button" class="copybtn" data-text="cargo add valkyr-core" @click="copy($event)" :class="{ 'is-done': done }" aria-label="${esc(t('copy.copy'))}: cargo add valkyr-core"><span class="copy-idle">${icon('copy', 16)}</span><span class="copy-done">${icon('check', 16)}</span><span class="copy-text" aria-live="polite" v-text="done ? '${esc(t('copy.copied'))}' : ''"></span></button>
</div>
</div>
<div class="wrap hh-ledger">
${stats.map(([n, label], k) => `<p class="hh-stat"><span class="hh-stat-n" aria-hidden="true">${roman(k + 1)}</span><b data-count="${n}">${n}</b><span>${esc(label)}</span></p>`).join('')}
</div>
<script type="application/json" class="hh-strings">${safeJson({ player: t('radar.player'), trust: t('radar.trust'), actions: { Kick: t('action.Kick') } })}</script>
<a class="hh-enter" href="#trial"><span>${esc(t('hall.enter'))}</span>${icon('arrow-down', 16)}</a>
</section>`;
}

// ---------------------------------------------------------------- the trial

// Cheats the visitor can send in, by the site's existing cheat names.
const CHEATS = [
  ['aimbot', 'cheat.blatant_aimbot', 'target'],
  ['speed', 'cheat.speedhack', 'zap'],
  ['wall', 'cheat.wallhack', 'eye'],
  ['teleport', 'cheat.teleport', 'move'],
];

export function trial(ctx, sec) {
  const { S, t } = ctx;
  const { icon } = S;
  // Every string the simulation prints, in this page's language.
  const strings = {
    player: t('radar.player'),
    truth: t('trial.truth'),
    weight: t('trial.weight'),
    trust: t('radar.trust'),
    probability: t('radar.probability'),
    play: t('radar.play'),
    pause: t('radar.pause'),
    announce: t('trial.announce'),
    actions: Object.fromEntries(['None', 'Log', 'Review', 'ShadowQueue', 'Kick'].map((a) => [a, t('action.' + a)])),
    sum: Object.fromEntries(['aim.snap', 'aim.model', 'movement.speed', 'network.timescale', 'info.decoy'].map((r) => [r, t('trial.s.' + r)])),
    teleport: t('verdict.movement.teleport'),
  };
  const json = safeJson(strings);
  const ticks = [
    ['Review', 60],
    ['ShadowQueue', 85],
    ['Kick', 97],
  ];
  const body = `<div class="trial" data-trial>
<div class="tr-stage">
<canvas class="tr-arena" aria-hidden="true"></canvas>
<div class="tr-hud" aria-hidden="true"><span class="tr-clock">00:00</span></div>
</div>
<div class="tr-side">
<div class="tr-controls">
<p class="tr-label" id="tr-send-l">${esc(t('trial.send'))}</p>
<div class="tr-cheats" role="group" aria-labelledby="tr-send-l">${CHEATS.map(([id, key, ic]) => `<button type="button" class="tr-cheat" data-cheat="${id}">${icon(ic, 16)}<span>${esc(t(key))}</span></button>`).join('')}</div>
<div class="tr-run"><button type="button" class="tr-btn tr-toggle" aria-pressed="false">${icon('pause', 16)}<span class="tr-toggle-l">${esc(t('radar.pause'))}</span></button><button type="button" class="tr-btn tr-reset">${icon('rotate-ccw', 16)}<span>${esc(t('radar.restart'))}</span></button></div>
</div>
<h3 class="tr-h">${esc(t('trial.ledger'))}</h3>
<p class="tr-scale">${ticks.map(([a, p]) => `<span><b>${p / 100}</b> ${esc(t('action.' + a))}</span>`).join('')}</p>
<ol class="tr-ledger"></ol>
<h3 class="tr-h">${esc(t('trial.feed'))}</h3>
<ol class="tr-feed"><li class="tr-quiet">${esc(t('trial.quiet'))}</li></ol>
<p class="sr-only" aria-live="polite" data-tr-live></p>
</div>
<script type="application/json" class="tr-strings">${json}</script>
</div>
<p class="tr-note">${icon('info', 14)}<span>${esc(t('trial.note'))}</span></p>`;
  return sec(ctx, 'trial', 'trial', body, 'sec-trial');
}
