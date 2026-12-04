// Landing sections that explain one subsystem each with its own interactive
// piece: real time detection (tier 2 and the signed guard signals), the aim
// trace scope, storage, the enforcement rail and the operator panel
// screenshots. Facts are read from the Rust sources, docs/openapi.json and
// docs/data/demo.json at build time.
import { escHtml as esc } from './md.mjs';

const num = (x, d = 1) => (Number.isInteger(x) ? String(x) : x.toFixed(d));

// ---------------------------------------------------------------- real time detection

/** `(type, rule, severity, llr, description)` rows of SIGNAL_TYPES in guard.rs. */
export function guardSignals(S) {
  const src = S.readOpt('crates/valkyr-server/src/guard.rs') || '';
  const out = [];
  const re = /\(\s*"(\w+)",\s*"([\w.]+)",\s*([\d.]+),\s*([\d.]+),\s*"([^"]+)",?\s*\)/g;
  let m;
  while ((m = re.exec(src))) out.push({ type: m[1], rule: m[2], severity: +m[3], llr: +m[4], text: m[5] });
  return out;
}

const SCENARIOS = [
  { id: 'ce', icon: 'search-scan', guard: 'memory_editor', scan: ['known_tool', 'known_tool_window', 'memory_handle_holder'] },
  { id: 'edit', icon: 'file-code', guard: 'integrity_violation', scan: ['code_modified', 'rodata_modified', 'inline_hook', 'import_patched'] },
  { id: 'inject', icon: 'syringe', guard: 'injected_code', scan: ['loadlibrary_thread', 'foreign_thread', 'manual_mapped_image', 'preload'] },
  { id: 'debug', icon: 'bug', guard: 'debugger', scan: ['debugger_attached', 'hardware_breakpoint', 'unexpected_exception', 'tracer'] },
  { id: 'driver', icon: 'cpu', guard: 'vulnerable_driver', scan: ['known_driver'] },
  { id: 'silence', icon: 'wifi-off', guard: 'heartbeat_loss', scan: ['silent', 'frozen', 'stalled'] },
];

export function realtime(ctx, sec) {
  const { S, t } = ctx;
  const { icon } = S;
  const sigs = guardSignals(S);
  if (!sigs.length) return '';
  const byType = Object.fromEntries(sigs.map((s) => [s.type, s]));
  const list = SCENARIOS.filter((x) => byType[x.guard]);
  const tabs = list
    .map((x, k) => `<button type="button" role="radio" data-v="${k}" aria-checked="${k === 0}" :aria-checked="String(sel === ${k})" tabindex="${k === 0 ? 0 : -1}" :tabindex="sel === ${k} ? 0 : -1" @click="sel = ${k}"><span class="rt-ic">${icon(x.icon, 18)}</span><span>${esc(t(`rt.s.${x.id}`))}</span></button>`)
    .join('');
  const panels = list
    .map((x, k) => {
      const g = byType[x.guard];
      return `<div class="rt-panel" data-k="${k}"${k ? ' hidden' : ''} :hidden="sel !== ${k}">
<ol class="rt-chain">
<li class="rt-step s1"><span class="rt-n">01</span><h4>${esc(t('rt.stepAttack'))}</h4><p>${esc(t(`rt.s.${x.id}.do`))}</p></li>
<li class="rt-step s2"><span class="rt-n">02</span><h4>${esc(t('rt.stepSee'))}</h4><p>${esc(t(`rt.s.${x.id}.see`))}</p><p class="rt-codes">${x.scan.map((c) => `<code>${esc(c)}</code>`).join('')}</p></li>
<li class="rt-step s3"><span class="rt-n">03</span><h4>${esc(t('rt.stepStream'))}</h4><p>${esc(t('rt.stream'))}</p><p class="rt-codes"><code>POST /v1/guard/signals</code></p></li>
<li class="rt-step s4"><span class="rt-n">04</span><h4>${esc(t('rt.stepServer'))}</h4><p><code>${esc(g.rule)}</code></p><div class="rt-meter"><span>${esc(t('rt.severity'))}</span><i style="--w:${(g.severity * 100).toFixed(0)}%"></i><b>${g.severity}</b></div><div class="rt-meter llr"><span>${esc(t('rt.weight'))}</span><i style="--w:${Math.min(100, g.llr * 80).toFixed(0)}%"></i><b>${g.llr}</b></div><p class="small muted">${esc(g.text)}</p></li>
<li class="rt-step s5"><span class="rt-n">05</span><h4>${esc(t('rt.stepVerdict'))}</h4><p>${esc(t('rt.outcome'))}</p></li>
</ol>
</div>`;
    })
    .join('');
  const table = `<div class="tbl-wrap" tabindex="0" role="region" aria-label="${esc(t('rt.tableTitle'))}"><table class="data compact"><thead><tr><th scope="col">${esc(t('rt.colSignal'))}</th><th scope="col">${esc(t('docs.rule'))}</th><th scope="col" class="num">${esc(t('rt.severity'))}</th><th scope="col" class="num">${esc(t('rt.weight'))}</th></tr></thead><tbody>${sigs
    .map((s) => `<tr><th scope="row"><code>${esc(s.type)}</code><small>${esc(s.text)}</small></th><td><code>${esc(s.rule)}</code></td><td class="num">${s.severity}</td><td class="num">${s.llr}</td></tr>`)
    .join('')}</tbody></table></div>`;
  const body = `<div class="rt reveal" v-data="{ sel: 0 }">
<div class="rt-console">
<div class="rt-tabs" role="radiogroup" aria-label="${esc(t('rt.pick'))}" @keydown="segKey($event)">${tabs}</div>
<div class="rt-screen" aria-live="polite"><div class="rt-scan" aria-hidden="true"></div>${panels}</div>
</div>
<div class="rt-facts">
<article class="panel"><h3>${icon('clock', 18)}${esc(t('rt.scheduleTitle'))}</h3><ul class="rt-sched"><li><b>${esc(t('rt.passBaseline'))}</b><span>${esc(t('rt.passBaselineBody'))}</span></li><li><b>${esc(t('rt.passFast'))}</b><span>${esc(t('rt.passFastBody'))}</span></li><li><b>${esc(t('rt.passDeep'))}</b><span>${esc(t('rt.passDeepBody'))}</span></li></ul></article>
<article class="panel"><h3>${icon('shield-check', 18)}${esc(t('rt.fairTitle'))}</h3><p>${esc(t('rt.fairBody'))}</p></article>
<article class="panel rt-table"><h3>${icon('list-checks', 18)}${esc(t('rt.tableTitle'))}</h3>${table}<p class="gen-note">${icon('sparkles', 14)}<span>${esc(t('docs.generated', undefined, { source: 'crates/valkyr-server/src/guard.rs' }))}</span></p></article>
</div>
</div>`;
  return sec(ctx, 'realtime', 'rt', body, 'sec-rt');
}

// ---------------------------------------------------------------- aim trace scope

/** Angular speed of the view (deg/s) per player from the recorded match. */
function yawSeries(frames) {
  const out = [];
  for (let k = 1; k < frames.length; k++) {
    const [t0, , , y0] = frames[k - 1];
    const [t1, , , y1] = frames[k];
    let d = y1 - y0;
    while (d > 180) d -= 360;
    while (d < -180) d += 360;
    const dt = t1 - t0 || 1e-3;
    out.push([t1, Math.abs(d) / dt]);
  }
  return out;
}

export function aimScope(ctx) {
  const { S, t } = ctx;
  const { icon } = S;
  const demo = S.data.demo;
  if (!demo || !demo.frames) return '';
  const W = 640;
  const H = 220;
  const P = { l: 44, r: 10, t: 14, b: 28 };
  const series = demo.players.map((p, i) => yawSeries(demo.frames[i]));
  const peak = Math.max(...series.flat().map((x) => x[1]));
  const top = Math.max(200, Math.ceil(peak / 200) * 200);
  const X = (s) => P.l + (s / demo.duration_s) * (W - P.l - P.r);
  const Y = (v) => H - P.b - (Math.sqrt(v) / Math.sqrt(top)) * (H - P.t - P.b);
  let grid = '';
  for (const v of [0, top / 16, top / 4, top]) grid += `<path d="M${P.l} ${Y(v).toFixed(1)} H${W - P.r}"/><text x="${P.l - 6}" y="${(Y(v) + 4).toFixed(1)}" text-anchor="end">${Math.round(v)}</text>`;
  for (let s = 0; s <= demo.duration_s; s += 10) grid += `<text x="${X(s).toFixed(1)}" y="${H - 8}" text-anchor="${s === 0 ? 'start' : s + 10 > demo.duration_s ? 'end' : 'middle'}">${s} s</text>`;
  const order = demo.players.map((p, i) => i).sort((a, b) => Number(demo.players[a].role.startsWith('honest')) - Number(demo.players[b].role.startsWith('honest')));
  const lines = order
    .map((i, k) => {
      const p = demo.players[i];
      const d = series[i].map(([s, v], j) => `${j ? 'L' : 'M'}${X(s).toFixed(1)} ${Y(v).toFixed(1)}`).join('');
      const vs = demo.verdicts.filter((v) => v.player === p.id);
      const marks = vs.map((v) => `<g class="vmark act-${v.action.toLowerCase()}" transform="translate(${X(v.t).toFixed(1)} ${P.t})"><path d="M0 0 V${H - P.t - P.b}"/><circle r="4" cy="0"/></g>`).join('');
      return `<g class="aim-line${p.role.startsWith('honest') ? '' : ' cheat'}"${k ? ' style="display:none"' : ''} :style="{ display: who === ${k} ? '' : 'none' }"><path d="${d}" class="aim-path"/>${marks}</g>`;
    })
    .join('');
  const picks = order
    .map((i, k) => {
      const p = demo.players[i];
      const cheat = !p.role.startsWith('honest');
      return `<button type="button" role="radio" data-v="${k}" class="${cheat ? 'is-cheat' : ''}" aria-checked="${k === 0}" :aria-checked="String(who === ${k})" tabindex="${k === 0 ? 0 : -1}" :tabindex="who === ${k} ? 0 : -1" @click="who = ${k}"><b>${p.id}</b><span>${esc(t('role.' + p.role, p.role))}</span></button>`;
    })
    .join('');
  const infos = order
    .map((i, k) => {
      const p = demo.players[i];
      const vs = demo.verdicts.filter((v) => v.player === p.id);
      const s = series[i].map((x) => x[1]);
      const mean = s.reduce((a, b) => a + b, 0) / s.length;
      return `<div class="aim-info"${k ? ' hidden' : ''} :hidden="who !== ${k}"><p class="aim-who"><b>${esc(t('radar.player', undefined, { id: p.id }))}</b> <span class="pill act-${p.final_action.toLowerCase()}">${esc(t('action.' + p.final_action))}</span></p>
<dl class="aim-stats"><div><dt>${esc(t('aim.peak'))}</dt><dd>${Math.round(Math.max(...s))} deg/s</dd></div><div><dt>${esc(t('aim.mean'))}</dt><dd>${Math.round(mean)} deg/s</dd></div><div><dt>${esc(t('aim.flags'))}</dt><dd>${vs.length}</dd></div></dl>
${vs.length ? `<ul class="aim-vs">${vs.slice(0, 4).map((v) => `<li><span class="fv-time">${num(v.t)} s</span><code>${esc(v.rule)}</code><span class="pill act-${v.action.toLowerCase()}">${esc(t('action.' + v.action))}</span></li>`).join('')}</ul>` : `<p class="muted small">${esc(t('aim.clean'))}</p>`}</div>`;
    })
    .join('');
  return `<div class="aim-scope panel reveal" v-data="{ who: 0 }">
<div class="panel-head"><h3>${icon('target', 18)}${esc(t('aim.scopeTitle'))}</h3><span class="muted small">${esc(t('aim.scopeUnit'))}</span></div>
<p class="small">${esc(t('aim.scopeBody'))}</p>
<div class="aim-picks" role="radiogroup" aria-label="${esc(t('aim.pick'))}" @keydown="segKey($event)">${picks}</div>
<div class="aim-body">
<svg viewBox="0 0 ${W} ${H}" class="aim-chart" role="img" aria-label="${esc(t('aim.scopeTitle'))}"><g class="aim-grid">${grid}</g>${lines}</svg>
<div class="aim-side">${infos}</div>
</div>
</div>`;
}

/** The sequence model and ensemble explainer, read from seq.rs and trust.rs. */
export function seqExplainer(ctx) {
  const { S, t } = ctx;
  const { icon } = S;
  const seq = S.readOpt('crates/valkyr-core/src/seq.rs') || '';
  const trust = S.readOpt('crates/valkyr-core/src/trust.rs') || '';
  const chans = ((seq.match(/pub const CHANNELS[^=]*=\s*\[([\s\S]*?)\];/) || [])[1] || '').match(/"(\w+)"/g);
  const before = +((seq.match(/WINDOW_BEFORE: usize = (\d+)/) || [])[1] || 0);
  const after = +((seq.match(/WINDOW_AFTER: usize = (\d+)/) || [])[1] || 0);
  const grp = trust.match(/"aim_learned",\s*&\[([\s\S]*?)\],\s*([\d.]+),\s*([\d.]+)/);
  if (!chans || !before) return '';
  const members = grp ? grp[1].match(/"([\w.]+)"/g).map((x) => x.slice(1, -1)) : [];
  // Window strip: before ticks, the anchor, after ticks.
  const cells = [];
  const total = before + after;
  for (let k = 0; k < total; k++) cells.push(`<i class="${k === before - 1 ? 'anchor' : k >= before ? 'after' : ''}"></i>`);
  return `<div class="seq panel reveal">
<div class="panel-head"><h3>${icon('brain', 18)}${esc(t('aim.seqTitle'))}</h3><code>aim.seq</code></div>
<ol class="seq-steps">
<li><b>${esc(t('aim.seq1t'))}</b><p>${esc(t('aim.seq1', undefined, { n: chans.length }))}</p><p class="rt-codes">${chans.map((c) => `<code>${esc(c.slice(1, -1))}</code>`).join('')}</p></li>
<li><b>${esc(t('aim.seq2t'))}</b><p>${esc(t('aim.seq2', undefined, { before, after }))}</p><div class="seq-window" aria-hidden="true">${cells.join('')}</div></li>
<li><b>${esc(t('aim.seq3t'))}</b><p>${esc(t('aim.seq3'))}</p></li>
<li><b>${esc(t('aim.seq4t'))}</b><p>${esc(t('aim.seq4'))}</p></li>
${grp ? `<li><b>${esc(t('aim.seq5t'))}</b><p>${esc(t('aim.seq5', undefined, { cap: grp[2], discount: grp[3] }))}</p><p class="rt-codes">${members.map((c) => `<code>${esc(c)}</code>`).join('')}</p></li>` : ''}
</ol>
<p class="gen-note">${icon('sparkles', 14)}<span>${esc(t('docs.generated', undefined, { source: 'crates/valkyr-core/src/seq.rs, trust.rs' }))}</span></p>
</div>`;
}

// ---------------------------------------------------------------- storage

export function storage(ctx, sec) {
  const { S, t } = ctx;
  const { icon } = S;
  const corpus = [
    S.readOpt('crates/valkyr-server/src/config.rs'),
    S.readOpt('crates/valkyr-server/Cargo.toml'),
    S.readOpt('Cargo.toml'),
    JSON.stringify(S.data.integrations || {}),
  ].join('\n');
  const has = (re) => re.test(corpus);
  const backends = [
    ['sqlite', 'database', has(/sqlite/i)],
    ['postgres', 'server', has(/postgres/i)],
    // Kastor lives in the integrations repository (Node store, FiveM RP store).
    ['kastor', 'zap', has(/kastor/i) ? true : 'ext'],
    ['files', 'file-code', /Files/.test(corpus)],
  ];
  const now = [
    ['ledger', 'scale'],
    ['audit', 'file-search'],
    ['memory', 'cpu'],
  ];
  const body = `<div class="store">
<div class="store-now panel reveal"><h3>${icon('hard-drive', 18)}${esc(t('store.nowTitle'))}</h3><ul class="store-list">${now
    .map(([k, ic]) => `<li><span class="ictile">${icon(ic, 18)}</span><div><b>${esc(t(`store.${k}`))}</b><p>${t(`store.${k}Body`)}</p></div></li>`)
    .join('')}</ul>${S.codeWindow(t, '[server]\nstate_dir = "/var/lib/valkyr"\nsave_interval_secs = 60\n\n[storage]\nbackend = "sqlite"   # or "postgres", "files"\n# postgres: export VALKYR_DATABASE_URL=postgres://user:pass@db:5432/valkyr', 'toml', 'valkyr.toml', { lines: false })}</div>
<div class="store-back">${backends
    .map(([k, ic, ok], i) => `<article class="store-card reveal" style="--i:${i}"><div class="enf-head"><span class="ictile${k === 'kastor' ? ' gold' : ''}">${icon(ic, 20)}</span><span class="vk-status ${ok === 'ext' ? 'mid' : ok ? 'ok' : 'soon'}">${esc(t(ok === 'ext' ? 'store.external' : ok ? 'enforce.available' : 'enforce.planned'))}</span></div><h3>${esc(t(`store.${k}`))}</h3><p class="store-for">${esc(t(`store.${k}For`))}</p><p>${esc(t(`store.${k}Body`))}</p></article>`)
    .join('')}</div>
</div>`;
  return sec(ctx, 'storage', 'store', body);
}

// ---------------------------------------------------------------- enforcement rail

export function banRail(ctx) {
  const { S, t } = ctx;
  const { icon } = S;
  const spec = S.data.openapi;
  if (!spec) return '';
  const ops = [];
  for (const [p, o] of Object.entries(spec.paths || {})) for (const [m, op] of Object.entries(o)) ops.push({ path: p, method: m.toUpperCase(), id: op.operationId });
  const find = (re) => ops.filter((o) => re.test(o.path));
  const hooks = Object.keys(spec.webhooks || {});
  const stages = [
    ['flag', 'verdict', find(/\/actions$|\/verdicts$|\/evidence$/), hooks.filter((h) => /^(verdict|action)$/.test(h))],
    ['users', 'review', find(/\/review\/cases/), hooks.filter((h) => /^review/.test(h))],
    ['ban', 'ban', find(/\/bans|\/warnings|\/kicks|\/waves/), hooks.filter((h) => /^(ban|kick|warning|wave)/.test(h))],
    ['scale', 'appeal', find(/appeal/), hooks.filter((h) => /^appeal/.test(h))],
  ];
  return `<ol class="rail reveal">${stages
    .map(([ic, k, eps, wh], i) => `<li class="rail-step" style="--i:${i}"><div class="rail-node"><span class="ictile${k === 'ban' ? ' red' : ''}">${icon(ic, 20)}</span><b>${esc(t(`bans.${k}`))}</b></div><p>${esc(t(`bans.${k}Body`))}</p>${eps.length ? `<ul class="rail-eps">${eps.slice(0, 5).map((e) => `<li><span class="m m-${e.method.toLowerCase()}">${e.method}</span><code>${esc(e.path)}</code></li>`).join('')}</ul>` : ''}${wh.length ? `<p class="rail-hooks">${icon('send', 14)}${wh.map((h) => `<code>${esc(h)}</code>`).join('')}</p>` : ''}</li>`)
    .join('')}</ol>`;
}

// ---------------------------------------------------------------- operator panel screenshots

export const SCREENS = ['overview', 'review', 'player', 'bans', 'rules', 'tiers', 'webhooks', 'matches'];

export function screens(ctx) {
  const { S, t } = ctx;
  const { icon } = S;
  const have = new Set(S.readdirFiles('site/screens'));
  const list = SCREENS.filter((n) => have.has(`${n}.webp`) || have.has(`${n}-dark.webp`));
  if (!list.length) return '';
  const src = (n) => `${ctx.base}assets/screens/${n}`;
  const tabs = list
    .map((n, k) => `<button type="button" role="tab" id="shot-t${k}" aria-controls="shot-p${k}" aria-selected="${k === 0}" tabindex="${k === 0 ? 0 : -1}" :aria-selected="String(sel === ${k})" :tabindex="sel === ${k} ? 0 : -1" @click="sel = ${k}">${esc(t(`shots.${n}`))}</button>`)
    .join('');
  const panels = list
    .map((n, k) => {
      const lazy = k ? ' loading="lazy"' : '';
      const img = have.has(`${n}-dark.webp`)
        ? `<img class="only-dark" src="${src(n)}-dark.webp" alt="${esc(t(`shots.${n}Alt`))}" width="1200" height="1250" decoding="async"${lazy}><img class="only-light" src="${src(n)}-light.webp" alt="${esc(t(`shots.${n}Alt`))}" width="1200" height="1250" decoding="async" loading="lazy">`
        : `<img src="${src(n)}.webp" alt="${esc(t(`shots.${n}Alt`))}" width="1200" height="1000" decoding="async"${lazy}>`;
      return `<div role="tabpanel" id="shot-p${k}" aria-labelledby="shot-t${k}" class="shot-panel"${k ? ' hidden' : ''} :hidden="sel !== ${k}"><div class="browser"><div class="browser-bar" aria-hidden="true"><span class="lights"><i></i><i></i><i></i></span><span class="browser-url">127.0.0.1:7420 / ${esc(n)}</span></div><div class="browser-view">${img}</div></div><p class="shot-cap">${esc(t(`shots.${n}Cap`))}</p></div>`;
    })
    .join('');
  return `<div class="shots reveal" v-data="tabs(${list.length})">
<div role="tablist" class="shots-tabs" aria-label="${esc(t('shots.label'))}" @keydown="key($event)">${tabs}</div>
${panels}
<p class="note">${icon('info', 14)}${esc(t('shots.note'))}</p>
</div>`;
}

// ---------------------------------------------------------------- sequence model replay (ml-demo.json)

export function mlReplay(ctx) {
  const { S, t } = ctx;
  const { icon } = S;
  const md = S.data.mlDemo;
  if (!md || !Array.isArray(md.players) || md.players.length < 2) return '';
  const D = md.duration_s || 45;
  const thr = md.model && md.model.threshold_log_odds;
  const W = 600;
  const X = (s) => ((s / D) * W).toFixed(1);
  const lane = (p) => {
    const cheat = !String(p.role).startsWith('honest');
    // Aim error to the nearest visible enemy, 0 to 45 degrees.
    let d = '';
    let pen = false;
    for (const tk of p.ticks || []) {
      const e = tk[3];
      if (e == null) {
        pen = false;
        continue;
      }
      const y = (6 + (Math.min(45, Math.abs(e)) / 45) * 64).toFixed(1);
      d += `${pen ? 'L' : 'M'}${X(tk[0])} ${y}`;
      pen = true;
    }
    const shots = (p.shots || []).map((s) => `<path d="M${X(s[0])} 74 V80" class="${s[1] ? 'hit' : ''}"/>`).join('');
    // Aggregate log odds, -4 to 4, and window probability bars.
    const lo = (v) => (150 - ((Math.max(-4, Math.min(4, v)) + 4) / 8) * 60).toFixed(1);
    const agg = (p.scores || []).filter((s) => s[2] != null);
    const aggD = agg.map((s, i) => `${i ? 'L' : 'M'}${X(s[0])} ${lo(s[2])}`).join('');
    const bars = (p.scores || []).map((s) => `<rect x="${(+X(s[0]) - 1.5).toFixed(1)}" y="${(150 - s[1] * 60).toFixed(1)}" width="3" height="${(s[1] * 60).toFixed(1)}"/>`).join('');
    const flags = (p.flags || []).map((f) => `<g class="mlflag" transform="translate(${X(f.t)} 0)"><path d="M0 0 V152"/><rect x="-1" y="0" width="52" height="14"/><text x="4" y="10">aim.seq</text></g>`).join('');
    const last = (p.scores || []).length ? p.scores[p.scores.length - 1] : null;
    const verdict = (p.flags || []).length ? `<span class="pill act-review">${esc(t('ml.flagged'))}</span>` : `<span class="pill act-log">${esc(t('ml.notFlagged'))}</span>`;
    return `<div class="ml-lane${cheat ? ' cheat' : ''}">
<div class="ml-lane-head"><b>${esc(t(cheat ? 'ml.demoCheat' : 'ml.demoClean'))}</b><span class="muted small">${esc(t('role.' + p.role, p.role))}</span>${verdict}</div>
<div class="ml-plot"><svg viewBox="0 -4 ${W} 160" preserveAspectRatio="none" aria-hidden="true">
<text x="2" y="4" class="lbl">${esc(t('ml.laneErr'))}</text><path d="${d}" class="err"/><g class="shots">${shots}</g>
<path d="M0 120 H${W}" class="zero"/>${thr != null ? `<path d="M0 ${lo(thr)} H${W}" class="thr"/>` : ''}<g class="bars">${bars}</g><path d="${aggD}" class="agg"/>
<text x="2" y="96" class="lbl">${esc(t('ml.laneScore'))}</text>${flags}
</svg><div class="curtain" :style="{ left: (t / ${D} * 100) + '%' }"></div><div class="playhead" :style="{ left: (t / ${D} * 100) + '%' }"></div></div>
${last ? `<p class="small muted">${esc(t('ml.laneFinal', undefined, { odds: last[2] == null ? '-' : last[2], windows: p.scores.length }))}</p>` : ''}
</div>`;
  };
  const players = [...md.players].sort((a, b) => Number(!String(a.role).startsWith('honest')) - Number(!String(b.role).startsWith('honest')));
  return `<div class="ml-demo panel reveal" v-data="mlReplay(${D})">
<div class="panel-head"><h3>${icon('activity', 18)}${esc(t('ml.demoTitle'))}</h3><div class="ml-ctl"><button type="button" class="btn-vk btn-primary-vk btn-sm" @click="toggle()" aria-pressed="false" :aria-pressed="String(playing)"><span v-text="playing ? '${esc(t('ml.demoPause'))}' : '${esc(t('ml.demoPlay'))}'">${esc(t('ml.demoPlay'))}</span></button><span class="ml-clock" v-text="clock">0.0 s</span></div></div>
<p class="small">${esc(t('ml.demoBody'))}</p>
${players.map(lane).join('')}
<div class="ml-legend small"><span><i class="vk-lg err"></i>${esc(t('ml.laneErr'))}</span><span><i class="vk-lg agg"></i>${esc(t('ml.laneAgg'))}</span><span><i class="vk-lg bar"></i>${esc(t('ml.laneWin'))}</span><span><i class="vk-lg thr"></i>${esc(t('ml.demoThreshold'))}${thr != null ? ` ${thr}` : ''}</span></div>
<p class="note">${icon('info', 14)}${esc(t('ml.demoNote'))}</p>
</div>`;
}

/** False positive table of the sequence model from ml-eval.json. */
export function seqFpTable(ctx) {
  const { S, t } = ctx;
  const me = S.data.mlEval;
  const pm = me && me.held_out && me.held_out.player_match;
  if (!pm || !Array.isArray(pm.fp_table)) return '';
  const kinds = ['blatant_aimbot', 'humanized_aimbot', 'low_fov_assist', 'triggerbot'];
  const rows = pm.fp_table
    .map((r) => `<tr${r.chosen ? ' class="total"' : ''}><td class="num">${r.aggregate_threshold}${r.chosen ? ' *' : ''}</td><td class="num">${r.fp_per_1000_player_matches} <small class="muted">(${esc(t('ml.upTo'))} ${r.fp_per_1000_upper_95})</small></td>${kinds.map((k) => `<td class="num">${Math.round((r.tpr_by_kind[k] || 0) * 100)}%</td>`).join('')}</tr>`)
    .join('');
  return `<h4 class="tbl-h">${esc(t('ml.seqFpTitle'))}</h4><div class="tbl-wrap" tabindex="0" role="region" aria-label="${esc(t('ml.seqFpTitle'))}"><table class="data compact"><thead><tr><th scope="col" class="num">${esc(t('ml.thr'))}</th><th scope="col" class="num">${esc(t('ml.fpPer1000'))}</th>${kinds.map((k) => `<th scope="col" class="num">${esc(t('cheat.' + k, k))}</th>`).join('')}</tr></thead><tbody>${rows}</tbody></table></div><p class="small muted">${esc(t('ml.seqFpNote', undefined, { honest: pm.honest_player_matches }))}</p>`;
}

// ---------------------------------------------------------------- installer screenshots

export function installerShots(ctx) {
  const { S, t } = ctx;
  const files = S.readdirFiles('docs/assets/installer').filter((f) => /\.(png|webp)$/.test(f)).sort();
  if (!files.length) return '';
  const tabs = files
    .map((f, k) => `<button type="button" role="tab" id="inst-t${k}" aria-controls="inst-p${k}" aria-selected="${k === 0}" tabindex="${k === 0 ? 0 : -1}" :aria-selected="String(sel === ${k})" :tabindex="sel === ${k} ? 0 : -1" @click="sel = ${k}"><span class="inst-n">${k + 1}</span>${esc(t('inst.' + f.replace(/^\d+-|\.\w+$/g, ''), f.replace(/^\d+-|\.\w+$/g, '')))}</button>`)
    .join('');
  const panels = files
    .map((f, k) => `<div role="tabpanel" id="inst-p${k}" aria-labelledby="inst-t${k}"${k ? ' hidden' : ''} :hidden="sel !== ${k}"><img src="${ctx.base}assets/installer/${f}" alt="${esc(t('inst.alt', undefined, { step: t('inst.' + f.replace(/^\d+-|\.\w+$/g, ''), f) }))}" width="880" height="560" loading="lazy" decoding="async"></div>`)
    .join('');
  return `<div class="inst reveal" v-data="tabs(${files.length})">
<div class="inst-copy"><h3 class="sub-title">${esc(t('inst.title'))}</h3><p>${esc(t('inst.lead'))}</p><div role="tablist" class="inst-tabs" aria-label="${esc(t('inst.title'))}" aria-orientation="vertical" @keydown="key($event)">${tabs}</div></div>
<div class="inst-view">${panels}</div>
</div>`;
}
