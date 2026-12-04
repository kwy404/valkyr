// Original vector art for the valkyr site: the winged V mark, banners,
// the social card and the spot illustrations. Everything is hand written
// SVG built from plain path data (absolute M, L, C, Q and Z only, so the PNG
// rasterizer in png.mjs can draw the same shapes). Colors that must follow
// the page theme use CSS custom properties with a fallback.

const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
// Rough rendered width of a label, so translated text can be squeezed to fit a mock.
const textWidth = (s, size, bold) => [...String(s)].reduce((w, c) => w + (c.charCodeAt(0) > 0x2e80 ? 1 : bold ? 0.62 : 0.56), 0) * size;
export const fit = (s, size, max, bold) => (textWidth(s, size, bold) > max ? ` textLength="${max}" lengthAdjust="spacingAndGlyphs"` : '');
// Splits a sentence pair into lines at sentence ends.
const SENTENCE_END = new RegExp('(?<=[.' + String.fromCharCode(0x3002) + ']) *');
const sentences = (s) => String(s).split(SENTENCE_END).filter(Boolean);

// -------------------------------------------------------------------- mark

// The approved mark (site/brand/BRAND.md): two swept wings meeting in a V and
// a blade, point down, between them. 64 x 64 grid. Flat fills only: no
// gradients, glows or outlines on the mark itself.
export const MARK = {
  wings: 'M2 4L26 15V35L32 47L38 35V15L62 4L32 60Z',
  blade: 'M29 4H35V34.5L32 40.5L29 34.5Z',
};
// Custom wordmark, 203 x 40, drawn as paths (never a live font).
export const WORDMARK =
  'M0 0H8L15 25.5L22 0H30L19 40H11ZM41 0H49L60 40H52L50.4 34H39.6L38 40H30ZM41.3 27.5H48.7L45 14.5ZM70 0H77.5V32.5H93V40H70ZM100 0H107.5V16L118.5 0H127.5L114.5 19L128 40H119L107.5 23V40H100ZM137 0H145.5L151 12.5L156.5 0H165L154.75 22V40H147.25V22ZM175 0H195L202 7V17L196.5 23.5L203 40H194.5L188.5 24H182.5V40H175ZM182.5 7V17H193L195 15V9L193 7Z';

// Palette from BRAND.md. On dark: gold wings, cyan blade. On light: ink
// wings, amber blade. Gold and cyan never sit together on light.
export const BRAND = {
  night: '#06080c',
  tile: '#0b0f16',
  gold: '#f5b83d',
  cyan: '#3ad7ef',
  frost: '#eef2f7',
  bone: '#f2f0ea',
  ink: '#0e141d',
  amber: '#d18a0c',
};

/**
 * The mark as SVG children on the 64 grid. `theme`: 'dark', 'light' or
 * 'auto' (follows the page through --mark-wing and --mark-blade).
 */
export function emblem(theme = 'dark') {
  const wing = theme === 'light' ? BRAND.ink : theme === 'auto' ? 'var(--mark-wing, #f5b83d)' : BRAND.gold;
  const blade = theme === 'light' ? BRAND.amber : theme === 'auto' ? 'var(--mark-blade, #3ad7ef)' : BRAND.cyan;
  return `<path d="${MARK.wings}" fill="${wing}"/><path d="${MARK.blade}" fill="${blade}"/>`;
}

/** assets/logo.svg: the primary mark on dark. */
export function logoSvg(size = 128, title = 'valkyr') {
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="${size}" height="${size}" role="img" aria-label="${esc(title)}"><title>${esc(title)}</title>${emblem('dark')}</svg>\n`;
}

/** Header and footer lockup: theme aware mark plus the wordmark in currentColor. */
export function lockupSvg(height = 32) {
  const w = Math.round((212 / 64) * height);
  return `<svg class="lockup" viewBox="0 0 212 64" width="${w}" height="${height}" aria-hidden="true" focusable="false">${emblem('auto')}<path transform="translate(78 19) scale(.65)" d="${WORDMARK}" fill="currentColor"/></svg>`;
}

/** The mark alone, inline and theme aware, for small labels. */
export function markInline(size = 18) {
  return `<svg class="mark-inline" viewBox="0 0 64 64" width="${size}" height="${size}" aria-hidden="true" focusable="false">${emblem('auto')}</svg>`;
}

/** docs/favicon.svg: dark tile with the compact mark (no blade below 24 px). */
export function faviconSvg() {
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" rx="14" fill="${BRAND.tile}"/><path fill="${BRAND.gold}" transform="translate(7.4 9.4) scale(.77)" d="${MARK.wings}"/></svg>\n`;
}

// --------------------------------------------------------------- banners

const FONT = "'Chakra Petch','Bahnschrift','DIN Alternate','Segoe UI',system-ui,sans-serif";

/** The wordmark at cap height `h`, top left at (x, y). */
const wordmark = (x, y, h, fill) => `<path transform="translate(${x} ${y}) scale(${(h / 40).toFixed(4)})" d="${WORDMARK}" fill="${fill}"/>`;

/** assets/banner-light.svg and banner-dark.svg (1280 x 400). */
export function bannerSvg(theme, tagline) {
  const dark = theme === 'dark';
  const bg = dark ? BRAND.night : BRAND.bone;
  const ink = dark ? BRAND.frost : BRAND.ink;
  const sub = dark ? '#9aa6ba' : '#4a5568';
  const accent = dark ? BRAND.gold : BRAND.amber;
  const line = dark ? 'rgba(150,172,214,.07)' : 'rgba(30,42,64,.07)';
  let grid = '';
  for (let x = 0; x <= 1280; x += 40) grid += `<path d="M${x} 0 V400" stroke="${line}"/>`;
  for (let y = 0; y <= 400; y += 40) grid += `<path d="M0 ${y} H1280" stroke="${line}"/>`;
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1280 400" width="1280" height="400" role="img" aria-label="valkyr: ${esc(tagline)}">
<rect width="1280" height="400" fill="${bg}"/><g>${grid}</g>
<path d="M96 72 H128 M96 72 V104 M384 328 H352 M384 328 V296" stroke="${accent}" stroke-width="3" fill="none"/>
<g transform="translate(112 88) scale(3.5)">${emblem(theme)}</g>
<g>${wordmark(464, 132, 80, ink)}</g>
<text x="466" y="270" font-family="${FONT}" font-size="30" font-weight="500" fill="${sub}">${esc(tagline)}</text>
<rect x="466" y="300" width="96" height="6" fill="${accent}"/>
</svg>\n`;
}

/** docs/og.svg (1200 x 630). The PNG twin is drawn by png.mjs. */
export function ogSvg(tagA, tagB) {
  let grid = '';
  for (let x = 0; x <= 1200; x += 50) grid += `<path d="M${x} 0 V630" stroke="rgba(150,172,214,.06)"/>`;
  for (let y = 0; y <= 630; y += 50) grid += `<path d="M0 ${y} H1200" stroke="rgba(150,172,214,.06)"/>`;
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1200 630" width="1200" height="630">
<rect width="1200" height="630" fill="${BRAND.night}"/><g>${grid}</g>
<g transform="translate(${OG.mx} ${OG.my}) scale(${OG.ms})">${emblem('dark')}</g>
<g>${wordmark(OG.wx, OG.wy, OG.wh, BRAND.frost)}</g>
${[tagA, ...wrapWords(tagB)].map((s, k) => `<text x="${OG.wx}" y="${OG.ty + k * OG.lh}" font-family="${FONT}" font-size="28" font-weight="600" fill="${k ? BRAND.gold : BRAND.frost}">${esc(s)}</text>`).join('')}
<rect x="${OG.wx}" y="${OG.ty + 2 * OG.lh + 40}" width="64" height="4" fill="${BRAND.gold}"/>
</svg>\n`;
}
/** Shared layout of the social card, so og.svg and og.png match. */
export const OG = { mx: 96, my: 155, ms: 5, wx: 476, wy: 186, wh: 64, ty: 316, lh: 42 };
/** Splits a tagline into lines of at most n characters. */
export function wrapWords(s, n = 32) {
  const out = [];
  for (const w of String(s).split(' ')) {
    if (out.length && (out[out.length - 1] + ' ' + w).length <= n) out[out.length - 1] += ' ' + w;
    else out.push(w);
  }
  return out;
}

// ------------------------------------------------------------- hero scene

/**
 * Hero centerpiece: the mark on a solid HUD plate, rotating rings and three
 * readouts that name what the mark stands for (blade = server tier, wings =
 * client and kernel tiers). `L` holds the six translated labels.
 */
export function heroScene(L = {}) {
  let ticks = '';
  for (let a = 0; a < 360; a += 6) {
    const r1 = a % 30 === 0 ? 226 : 232;
    const rad = (a * Math.PI) / 180;
    ticks += `<path d="M${(280 + Math.cos(rad) * r1).toFixed(1)} ${(280 + Math.sin(rad) * r1).toFixed(1)} L${(280 + Math.cos(rad) * 238).toFixed(1)} ${(280 + Math.sin(rad) * 238).toFixed(1)}"/>`;
  }
  let sparks = '';
  const pts = [[96, 120], [470, 96], [508, 330], [64, 352], [420, 470], [150, 480], [380, 52], [520, 420], [40, 200], [360, 520]];
  pts.forEach(([x, y], k) => {
    sparks += `<rect class="spark" x="${x}" y="${y}" width="${k % 3 ? 3 : 5}" height="${k % 3 ? 3 : 5}" style="--d:${(k * 0.7).toFixed(1)}s"/>`;
  });
  // Plate: 264 square with chamfered corners, centred on 280.
  const p0 = 148;
  const p1 = 412;
  const c = 26;
  const plate = `M${p0 + c} ${p0} H${p1 - c} L${p1} ${p0 + c} V${p1 - c} L${p1 - c} ${p1} H${p0 + c} L${p0} ${p1 - c} V${p0 + c} Z`;
  const brackets = `M${p0 - 10} ${p0 + 30} V${p0 - 10} H${p0 + 30} M${p1 - 30} ${p0 - 10} H${p1 + 10} V${p0 + 30} M${p1 + 10} ${p1 - 30} V${p1 + 10} H${p1 - 30} M${p0 + 30} ${p1 + 10} H${p0 - 10} V${p1 - 30}`;
  const tag = (x, y, anchor, head, sub, cls) =>
    `<g class="hud-tag ${cls}"><text x="${x}" y="${y}" text-anchor="${anchor}" class="hud-h">${esc(head || '')}</text><text x="${x}" y="${y + 16}" text-anchor="${anchor}" class="hud-s">${esc(sub || '')}</text></g>`;
  return `<svg class="hero-scene" viewBox="0 0 560 560" width="560" height="560" aria-hidden="true" focusable="false">
<defs>
<radialGradient id="hs-halo" cx=".5" cy=".5" r=".5"><stop offset="0" stop-color="var(--vk-gold, #f5b83d)" stop-opacity=".34"/><stop offset=".5" stop-color="var(--vk-gold, #f5b83d)" stop-opacity=".08"/><stop offset="1" stop-color="var(--vk-gold, #f5b83d)" stop-opacity="0"/></radialGradient>
<linearGradient id="hs-beam" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="var(--vk-cyan, #3ad7ef)" stop-opacity="0"/><stop offset=".5" stop-color="var(--vk-cyan, #3ad7ef)" stop-opacity=".4"/><stop offset="1" stop-color="var(--vk-cyan, #3ad7ef)" stop-opacity="0"/></linearGradient>
</defs>
<circle cx="280" cy="280" r="276" fill="url(#hs-halo)"/>
<g class="beam"><path d="M268 0 H292 L300 560 H260 Z" fill="url(#hs-beam)" opacity=".5"/></g>
<g class="ring ring-a" fill="none" stroke="var(--hud, rgba(150,200,230,.45))" stroke-width="1.4">${ticks}<circle cx="280" cy="280" r="244" stroke-dasharray="2 10"/></g>
<g class="ring ring-b" fill="none" stroke="var(--vk-gold, #f5b83d)" stroke-width="2"><path d="M280 76 A204 204 0 0 1 484 280" stroke-dasharray="60 14 8 14"/><path d="M280 484 A204 204 0 0 1 76 280" stroke-dasharray="60 14 8 14" opacity=".6"/></g>
<g class="ring ring-c" fill="none" stroke="var(--vk-cyan, #3ad7ef)" stroke-width="1.6" opacity=".7"><circle cx="280" cy="280" r="180" stroke-dasharray="1 7"/></g>
<g class="sparks" fill="var(--vk-gold, #f5b83d)">${sparks}</g>
<g class="hud-lines" fill="none" stroke="var(--line-hi, rgba(150,190,230,.26))" stroke-width="1.2"><path d="M280 40 V${p0 - 14}"/><path d="M60 282 H${p0 - 14}"/><path d="M500 282 H${p1 + 14}"/></g>
<path d="${plate}" class="plate"/>
<path d="${brackets}" class="plate-brackets" fill="none" stroke-width="2.5"/>
<g class="mark" transform="translate(184 184) scale(3)">${emblem('auto')}</g>
${tag(280, 22, 'middle', L.server, L.serverSub, 'tag-server')}
${tag(12, 252, 'start', L.client, L.clientSub, 'tag-client')}
${tag(548, 252, 'end', L.kernel, L.kernelSub, 'tag-kernel')}
<path class="sweep" d="M60 0 L140 0 L60 560 L-20 560 Z" fill="#fff" opacity=".05"/>
</svg>`;
}

// ------------------------------------------------------ spot illustrations

/** Server tier: a rack stack under a shield. */
export function tierServerArt() {
  return `<svg viewBox="0 0 240 150" width="240" height="150" aria-hidden="true" focusable="false" class="spot">
<defs><linearGradient id="ts-a" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="var(--panel-hi)"/><stop offset="1" stop-color="var(--panel-lo)"/></linearGradient>
<linearGradient id="ts-g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffe2a0"/><stop offset="1" stop-color="#c47d14"/></linearGradient></defs>
<ellipse cx="120" cy="136" rx="92" ry="9" fill="var(--shadow-ink)"/>
${[0, 1, 2]
  .map(
    (k) => `<g transform="translate(46 ${30 + k * 32})"><path d="M0 8 L74 0 L148 8 L148 30 L74 38 L0 30 Z" fill="url(#ts-a)" stroke="var(--line-hi)"/><path d="M0 8 L74 16 L148 8 M74 16 V38" fill="none" stroke="var(--line-hi)"/>
<circle cx="14" cy="22" r="2.6" fill="var(--vk-green)"/><circle cx="23" cy="23" r="2.6" fill="var(--vk-cyan)"/><path d="M88 24 L136 20 M88 30 L120 27" stroke="var(--line-hi)" stroke-width="2"/></g>`,
  )
  .join('')}
<g transform="translate(152 6)"><path d="M28 0 L52 9 L52 32 C52 48 40 59 28 66 C16 59 4 48 4 32 L4 9 Z" fill="url(#ts-g)" stroke="#7a4a07" stroke-width="1.5"/><path d="M16 33 L25 42 L41 22" fill="none" stroke="#2a1a03" stroke-width="5" stroke-linecap="round" stroke-linejoin="round"/></g>
<path d="M8 70 H40 M8 78 H28 M200 104 H232 M212 112 H232" stroke="var(--vk-cyan)" stroke-width="2" opacity=".6"/>
</svg>`;
}

/** Client tier: a game window answering heartbeats. */
export function tierClientArt() {
  return `<svg viewBox="0 0 240 150" width="240" height="150" aria-hidden="true" focusable="false" class="spot">
<defs><linearGradient id="tc-s" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#173246"/><stop offset="1" stop-color="#0a1420"/></linearGradient></defs>
<ellipse cx="104" cy="138" rx="80" ry="8" fill="var(--shadow-ink)"/>
<rect x="24" y="20" width="160" height="104" rx="6" fill="var(--panel-lo)" stroke="var(--line-hi)" stroke-width="2"/>
<rect x="32" y="28" width="144" height="80" rx="3" fill="url(#tc-s)"/>
<path d="M32 92 L70 70 L92 82 L128 56 L176 76 L176 108 L32 108 Z" fill="#1f4a5e" opacity=".7"/>
<circle cx="104" cy="66" r="10" fill="none" stroke="#ff4d6d" stroke-width="2"/><path d="M104 50 V58 M104 74 V82 M88 66 H96 M112 66 H120" stroke="#ff4d6d" stroke-width="2"/>
<rect x="88" y="124" width="32" height="8" fill="var(--line-hi)"/>
<path class="pulse-line" d="M150 40 H170 L178 24 L188 58 L196 40 H232" fill="none" stroke="var(--vk-cyan)" stroke-width="3" stroke-linejoin="round" stroke-linecap="round"/>
<g transform="translate(196 76)"><rect width="34" height="40" rx="4" fill="var(--panel-hi)" stroke="var(--vk-gold)" stroke-width="2"/><path d="M8 14 H26 M8 22 H22 M8 30 H18" stroke="var(--vk-gold)" stroke-width="2"/></g>
</svg>`;
}

/** Optional kernel tier: a chip behind a dashed boundary with a consent switch. */
export function tierKernelArt() {
  let pins = '';
  for (let k = 0; k < 6; k++) pins += `<path d="M${84 + k * 13} 24 V34 M${84 + k * 13} 116 V126 M60 ${48 + k * 11} H70 M170 ${48 + k * 11} H180"/>`;
  return `<svg viewBox="0 0 240 150" width="240" height="150" aria-hidden="true" focusable="false" class="spot">
<defs><linearGradient id="tk-c" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="var(--panel-hi)"/><stop offset="1" stop-color="var(--panel-lo)"/></linearGradient></defs>
<rect x="34" y="10" width="172" height="130" rx="10" fill="none" stroke="var(--line-hi)" stroke-width="2" stroke-dasharray="7 7"/>
<g stroke="var(--line-hi)" stroke-width="3">${pins}</g>
<rect x="70" y="34" width="100" height="82" rx="6" fill="url(#tk-c)" stroke="var(--line-hi)" stroke-width="2"/>
<g transform="translate(103 52)"><rect x="0" y="16" width="34" height="26" rx="4" fill="var(--vk-violet)"/><path d="M6 16 V10 C6 1 28 1 28 10 V16" fill="none" stroke="var(--vk-violet)" stroke-width="4"/><circle cx="17" cy="28" r="3.5" fill="var(--panel-lo)"/></g>
<g transform="translate(176 112)"><rect width="46" height="24" rx="12" fill="var(--panel-lo)" stroke="var(--line-hi)" stroke-width="2"/><circle cx="12" cy="12" r="8" fill="var(--muted-ink)"/></g>
</svg>`;
}

/** 404: a radar that lost its contact. */
export function lostArt() {
  return `<svg viewBox="0 0 320 240" width="320" height="240" aria-hidden="true" focusable="false" class="spot lost">
<defs><radialGradient id="ls-r" cx=".5" cy=".5" r=".5"><stop offset="0" stop-color="var(--vk-cyan)" stop-opacity=".22"/><stop offset="1" stop-color="var(--vk-cyan)" stop-opacity="0"/></radialGradient>
<linearGradient id="ls-s" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="var(--vk-cyan)" stop-opacity="0"/><stop offset="1" stop-color="var(--vk-cyan)" stop-opacity=".55"/></linearGradient></defs>
<circle cx="160" cy="120" r="108" fill="url(#ls-r)" stroke="var(--line-hi)" stroke-width="2"/>
<circle cx="160" cy="120" r="72" fill="none" stroke="var(--line-hi)" stroke-dasharray="3 6"/><circle cx="160" cy="120" r="36" fill="none" stroke="var(--line-hi)"/>
<path d="M52 120 H268 M160 12 V228" stroke="var(--line-hi)"/>
<g class="radar-arm"><path d="M160 120 L268 120 A108 108 0 0 0 236 44 Z" fill="url(#ls-s)"/></g>
<text x="160" y="140" text-anchor="middle" font-family="var(--vk-display)" font-size="64" font-weight="700" fill="var(--vk-gold)">?</text>
</svg>`;
}

/** Closing CTA: the mark on a plate over a perspective grid horizon. */
export function horizonArt() {
  let grid = '';
  for (let k = -10; k <= 10; k++) grid += `<path d="M${400 + k * 18} 150 L${400 + k * 120} 300"/>`;
  for (let k = 0; k < 7; k++) {
    const y = 150 + Math.pow(k / 6, 1.8) * 150;
    grid += `<path d="M0 ${y.toFixed(1)} H800"/>`;
  }
  return `<svg viewBox="0 0 800 300" width="800" height="300" preserveAspectRatio="xMidYMax slice" aria-hidden="true" focusable="false" class="horizon">
<defs><radialGradient id="hz-g" cx=".5" cy=".5" r=".5"><stop offset="0" stop-color="var(--vk-gold)" stop-opacity=".5"/><stop offset="1" stop-color="var(--vk-gold)" stop-opacity="0"/></radialGradient>
<linearGradient id="hz-f" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="var(--vk-gold)" stop-opacity=".0"/><stop offset="1" stop-color="var(--vk-gold)" stop-opacity=".35"/></linearGradient></defs>
<ellipse cx="400" cy="150" rx="300" ry="90" fill="url(#hz-g)"/>
<g stroke="url(#hz-f)" stroke-width="1.2">${grid}</g>
<path d="M362 64 H438 L452 78 V140 L438 154 H362 L348 140 V78 Z" fill="var(--panel)" stroke="var(--line-hi)"/><g transform="translate(372 81) scale(.875)">${emblem('auto')}</g>
</svg>`;
}

// ------------------------------------------------- product mocks (original)

/** Operator dashboard mock, drawn from scratch. `t(key)` gives labels. */
export function dashboardMock(t) {
  const bars = [38, 52, 44, 61, 58, 72, 66, 80, 74, 90, 86, 97];
  const line = [72, 70, 74, 69, 63, 66, 58, 61, 55, 49, 52, 46].map((v, k) => `${60 + k * 38},${80 + v}`).join(' ');
  const rows = [
    ['#4127', 'movement.teleport', 'var(--vk-red)', '0.89'],
    ['#3310', 'aim.snap', 'var(--vk-gold)', '0.80'],
    ['#2981', 'network.timescale', 'var(--vk-gold)', '0.68'],
    ['#1764', 'info.decoy', 'var(--vk-cyan)', '0.31'],
  ];
  return `<svg viewBox="0 0 960 600" width="960" height="600" role="img" aria-label="${esc(t('apps.dashAlt'))}" class="mock">
<rect width="960" height="600" rx="14" fill="var(--mock-bg)"/>
<rect width="200" height="600" rx="14" fill="var(--mock-side)"/><rect x="186" width="14" height="600" fill="var(--mock-side)"/>
<g transform="translate(22 22) scale(.56)">${emblem('auto')}</g>
<text x="64" y="47" font-family="var(--vk-display)" font-size="18" font-weight="700" fill="var(--ink)">VALKYR</text>
${[t('apps.dash.nav1'), t('apps.dash.nav2'), t('apps.dash.nav3'), t('apps.dash.nav4'), t('apps.dash.nav5')]
  .map((s, k) => `<g transform="translate(18 ${96 + k * 44})">${k === 0 ? '<rect x="-4" y="-22" width="168" height="34" rx="6" fill="var(--mock-active)"/><rect x="-4" y="-22" width="3" height="34" fill="var(--vk-gold)"/>' : ''}<rect x="8" y="-12" width="14" height="14" rx="3" fill="none" stroke="${k === 0 ? 'var(--vk-gold)' : 'var(--muted-ink)'}" stroke-width="2"/><text x="34" y="0" font-family="var(--vk-text)" font-size="14" font-weight="600" fill="${k === 0 ? 'var(--ink)' : 'var(--muted-ink)'}">${esc(s)}</text></g>`)
  .join('')}
<text x="232" y="52" font-family="var(--vk-display)" font-size="24" font-weight="700" fill="var(--ink)">${esc(t('apps.dash.title'))}</text>
<g transform="translate(724 30)"><rect width="208" height="32" rx="16" fill="var(--mock-card)" stroke="var(--line-hi)"/><circle cx="20" cy="16" r="5" fill="var(--vk-green)"/><text x="34" y="21" font-family="var(--vk-mono)" font-size="12" fill="var(--muted-ink)">127.0.0.1:7420</text></g>
${[
  [t('apps.dash.k1'), '42', 'var(--vk-cyan)'],
  [t('apps.dash.k2'), '7', 'var(--vk-gold)'],
  [t('apps.dash.k3'), '3', 'var(--vk-red)'],
  [t('apps.dash.k4'), '0.0', 'var(--vk-green)'],
]
  .map(([l, v, c], k) => `<g transform="translate(${232 + k * 178} 82)"><rect width="164" height="92" rx="10" fill="var(--mock-card)" stroke="var(--line-hi)"/><rect width="164" height="3" rx="1.5" fill="${c}"/><text x="16" y="32" font-family="var(--vk-text)" font-size="12" font-weight="600" fill="var(--muted-ink)">${esc(l)}</text><text x="16" y="72" font-family="var(--vk-display)" font-size="34" font-weight="700" fill="var(--ink)">${v}</text></g>`)
  .join('')}
<g transform="translate(232 194)"><rect width="430" height="200" rx="10" fill="var(--mock-card)" stroke="var(--line-hi)"/>
<text x="16" y="30" font-family="var(--vk-text)" font-size="13" font-weight="700" fill="var(--ink)">${esc(t('apps.dash.chart'))}</text>
${bars.map((h, k) => `<rect x="${22 + k * 33}" y="${180 - h}" width="20" height="${h}" rx="3" fill="var(--vk-gold)" opacity="${(0.35 + k * 0.05).toFixed(2)}"/>`).join('')}
<polyline points="${line}" transform="translate(-40 -28)" fill="none" stroke="var(--vk-cyan)" stroke-width="2.5"/></g>
<g transform="translate(680 194)"><rect width="252" height="200" rx="10" fill="var(--mock-card)" stroke="var(--line-hi)"/>
<text x="16" y="30" font-family="var(--vk-text)" font-size="13" font-weight="700" fill="var(--ink)">${esc(t('apps.dash.review'))}</text>
${[0, 1, 2].map((k) => `<g transform="translate(16 ${50 + k * 46})"><rect width="220" height="36" rx="6" fill="var(--mock-bg)"/><text x="12" y="23" font-family="var(--vk-mono)" font-size="12" fill="var(--ink)">case_${1041 + k}</text><rect x="150" y="10" width="${54 - k * 12}" height="16" rx="8" fill="var(--vk-violet)" opacity=".85"/></g>`).join('')}</g>
<g transform="translate(232 414)"><rect width="700" height="162" rx="10" fill="var(--mock-card)" stroke="var(--line-hi)"/>
<text x="16" y="30" font-family="var(--vk-text)" font-size="13" font-weight="700" fill="var(--ink)">${esc(t('apps.dash.verdicts'))}</text>
${rows.map(([p, r, c, prob], k) => `<g transform="translate(16 ${46 + k * 28})"><text x="0" y="16" font-family="var(--vk-mono)" font-size="12" fill="var(--muted-ink)">${p}</text><text x="80" y="16" font-family="var(--vk-mono)" font-size="12" fill="var(--ink)">${r}</text><rect x="300" y="6" width="300" height="10" rx="5" fill="var(--mock-bg)"/><rect x="300" y="6" width="${Math.round(+prob * 300)}" height="10" rx="5" fill="${c}"/><text x="620" y="16" font-family="var(--vk-mono)" font-size="12" fill="var(--ink)">${prob}</text></g>`).join('')}</g>
</svg>`;
}

/** Tray companion popover mock. */
export function trayMock(t) {
  const tier = (y, title, state, on, color) => `<g transform="translate(20 ${y})"><rect width="280" height="58" rx="10" fill="var(--mock-card)" stroke="var(--line-hi)"/><rect x="14" y="15" width="28" height="28" rx="7" fill="${color}" opacity=".18"/><rect x="22" y="23" width="12" height="12" rx="3" fill="${color}"/><text x="54" y="26" font-family="var(--vk-text)" font-size="13" font-weight="700" fill="var(--ink)"${fit(title, 13, 160, true)}>${esc(title)}</text><text x="54" y="44" font-family="var(--vk-text)" font-size="11" fill="var(--muted-ink)"${fit(state, 11, 160)}>${esc(state)}</text><g transform="translate(222 19)"><rect width="40" height="20" rx="10" fill="${on ? 'var(--vk-gold)' : 'var(--mock-bg)'}" stroke="var(--line-hi)"/><circle cx="${on ? 30 : 10}" cy="10" r="7" fill="${on ? '#1b1203' : 'var(--muted-ink)'}"/></g></g>`;
  return `<svg viewBox="0 0 320 420" width="320" height="420" role="img" aria-label="${esc(t('apps.trayAlt'))}" class="mock">
<rect width="320" height="420" rx="16" fill="var(--mock-bg)" stroke="var(--line-hi)"/>
<g transform="translate(20 20) scale(.6)">${emblem('auto')}</g>
<text x="66" y="40" font-family="var(--vk-display)" font-size="16" font-weight="700" fill="var(--ink)">VALKYR</text>
<text x="66" y="56" font-family="var(--vk-text)" font-size="11" fill="var(--muted-ink)"${fit(t('apps.tray.tagline'), 11, 236)}>${esc(t('apps.tray.tagline'))}</text>
<g transform="translate(20 80)"><rect width="280" height="96" rx="12" fill="var(--mock-active)"/><circle cx="40" cy="48" r="22" fill="none" stroke="var(--vk-green)" stroke-width="4"/><path d="M30 48 L37 55 L51 40" fill="none" stroke="var(--vk-green)" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"/>
<text x="76" y="42" font-family="var(--vk-display)" font-size="18" font-weight="700" fill="var(--ink)">${esc(t('apps.tray.state'))}</text>${sentences(t('apps.tray.sub')).slice(0, 2).map((line, k) => `<text x="76" y="${60 + k * 14}" font-family="var(--vk-text)" font-size="11" fill="var(--muted-ink)"${fit(line, 11, 192)}>${esc(line)}</text>`).join('')}</g>
${tier(192, t('apps.tray.t1'), t('apps.tray.on'), true, 'var(--vk-gold)')}
${tier(258, t('apps.tray.t2'), t('apps.tray.on'), true, 'var(--vk-cyan)')}
${tier(324, t('apps.tray.t3'), t('apps.tray.off'), false, 'var(--vk-violet)')}
</svg>`;
}
