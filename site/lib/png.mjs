// A tiny rasterizer and PNG encoder for the social card (docs/og.png).
// No dependencies: polygons are filled on a 3x supersampled grid, text uses
// a hand drawn stroke font (uppercase, digits and a little punctuation), and
// the PNG is written with node:zlib. Output is deterministic byte for byte.
import { deflateSync } from 'node:zlib';
import { MARK, WORDMARK, BRAND, OG, wrapWords } from './art.mjs';

const SS = 3;

const CRC_TABLE = (() => {
  const t = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    t[n] = c >>> 0;
  }
  return t;
})();
function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) c = CRC_TABLE[(c ^ buf[i]) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}
function chunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length);
  const td = Buffer.concat([Buffer.from(type, 'ascii'), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(td));
  return Buffer.concat([len, td, crc]);
}
export function encodePng(w, h, rgb) {
  const raw = Buffer.alloc((w * 3 + 1) * h);
  for (let y = 0; y < h; y++) {
    raw[y * (w * 3 + 1)] = 0;
    rgb.copy ? rgb.copy(raw, y * (w * 3 + 1) + 1, y * w * 3, (y + 1) * w * 3) : raw.set(rgb.subarray(y * w * 3, (y + 1) * w * 3), y * (w * 3 + 1) + 1);
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(w, 0);
  ihdr.writeUInt32BE(h, 4);
  ihdr[8] = 8;
  ihdr[9] = 2;
  return Buffer.concat([Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]), chunk('IHDR', ihdr), chunk('IDAT', deflateSync(raw, { level: 9 })), chunk('IEND', Buffer.alloc(0))]);
}

// ----------------------------------------------------------- path flattening

function parsePath(d) {
  const toks = d.match(/[MLCQZHV]|-?\d+(?:\.\d+)?/g);
  const polys = [];
  let cur = null;
  let x = 0;
  let y = 0;
  let i = 0;
  let cmd = '';
  const num = () => +toks[i++];
  while (i < toks.length) {
    if (/[A-Z]/.test(toks[i])) cmd = toks[i++];
    if (cmd === 'M') {
      x = num();
      y = num();
      cur = [[x, y]];
      polys.push(cur);
      cmd = 'L';
    } else if (cmd === 'L') {
      x = num();
      y = num();
      cur.push([x, y]);
    } else if (cmd === 'H') {
      x = num();
      cur.push([x, y]);
    } else if (cmd === 'V') {
      y = num();
      cur.push([x, y]);
    } else if (cmd === 'C') {
      const [x1, y1, x2, y2, x3, y3] = [num(), num(), num(), num(), num(), num()];
      for (let k = 1; k <= 16; k++) {
        const t = k / 16;
        const u = 1 - t;
        cur.push([u * u * u * x + 3 * u * u * t * x1 + 3 * u * t * t * x2 + t * t * t * x3, u * u * u * y + 3 * u * u * t * y1 + 3 * u * t * t * y2 + t * t * t * y3]);
      }
      x = x3;
      y = y3;
    } else if (cmd === 'Q') {
      const [x1, y1, x2, y2] = [num(), num(), num(), num()];
      for (let k = 1; k <= 12; k++) {
        const t = k / 12;
        const u = 1 - t;
        cur.push([u * u * x + 2 * u * t * x1 + t * t * x2, u * u * y + 2 * u * t * y1 + t * t * y2]);
      }
      x = x2;
      y = y2;
    } else if (cmd === 'Z') {
      cmd = '';
    } else i++;
  }
  return polys;
}

// ------------------------------------------------------------------ canvas

class Canvas {
  constructor(w, h) {
    this.w = w;
    this.h = h;
    this.W = w * SS;
    this.H = h * SS;
    this.px = new Float32Array(this.W * this.H * 3);
    this.mask = new Uint8Array(this.W * this.H);
  }
  /** Fills polygons (nonzero within one call) into the mask; returns bbox. */
  cover(polys) {
    const { W, H, mask } = this;
    let y0 = Infinity;
    let y1 = -Infinity;
    let x0 = Infinity;
    let x1 = -Infinity;
    const edges = [];
    for (const p of polys) {
      for (let k = 0; k < p.length; k++) {
        const a = p[k];
        const b = p[(k + 1) % p.length];
        const ax = a[0] * SS;
        const ay = a[1] * SS;
        const bx = b[0] * SS;
        const by = b[1] * SS;
        if (ay === by) continue;
        edges.push(ay < by ? [ax, ay, bx, by, 1] : [bx, by, ax, ay, -1]);
        y0 = Math.min(y0, ay, by);
        y1 = Math.max(y1, ay, by);
        x0 = Math.min(x0, ax, bx);
        x1 = Math.max(x1, ax, bx);
      }
    }
    const ys = Math.max(0, Math.floor(y0));
    const ye = Math.min(H - 1, Math.ceil(y1));
    for (let y = ys; y <= ye; y++) {
      const sy = y + 0.5;
      const xs = [];
      for (const e of edges) {
        if (sy >= e[1] && sy < e[3]) xs.push([e[0] + ((sy - e[1]) / (e[3] - e[1])) * (e[2] - e[0]), e[4]]);
      }
      xs.sort((a, b) => a[0] - b[0]);
      let wind = 0;
      for (let k = 0; k < xs.length - 1; k++) {
        wind += xs[k][1];
        if (wind !== 0) {
          const xa = Math.max(0, Math.ceil(xs[k][0] - 0.5));
          const xb = Math.min(W - 1, Math.floor(xs[k + 1][0] - 0.5));
          for (let x = xa; x <= xb; x++) mask[y * W + x] = 1;
        }
      }
    }
    return [Math.max(0, Math.floor(x0)), ys, Math.min(W - 1, Math.ceil(x1)), ye];
  }
  /** Composites the mask with color(xu, yu) in output units, then clears it. */
  paint(bbox, color, alpha = 1) {
    const { W, mask, px } = this;
    const [x0, y0, x1, y1] = bbox;
    for (let y = y0; y <= y1; y++) {
      for (let x = x0; x <= x1; x++) {
        const i = y * W + x;
        if (!mask[i]) continue;
        mask[i] = 0;
        const c = color(x / SS, y / SS);
        const a = alpha * (c[3] === undefined ? 1 : c[3]);
        px[i * 3] += (c[0] - px[i * 3]) * a;
        px[i * 3 + 1] += (c[1] - px[i * 3 + 1]) * a;
        px[i * 3 + 2] += (c[2] - px[i * 3 + 2]) * a;
      }
    }
  }
  fill(polys, color, alpha = 1) {
    const fn = typeof color === 'function' ? color : () => color;
    this.paint(this.cover(polys), fn, alpha);
  }
  /** Per pixel shader over the whole canvas. */
  shade(fn) {
    const { W, H, px } = this;
    for (let y = 0; y < H; y++) {
      for (let x = 0; x < W; x++) {
        const i = (y * W + x) * 3;
        const c = fn(x / SS, y / SS, [px[i], px[i + 1], px[i + 2]]);
        px[i] = c[0];
        px[i + 1] = c[1];
        px[i + 2] = c[2];
      }
    }
  }
  toRgb() {
    const out = Buffer.alloc(this.w * this.h * 3);
    const { W, px } = this;
    for (let y = 0; y < this.h; y++) {
      for (let x = 0; x < this.w; x++) {
        for (let ch = 0; ch < 3; ch++) {
          let s = 0;
          for (let dy = 0; dy < SS; dy++) for (let dx = 0; dx < SS; dx++) s += px[((y * SS + dy) * W + x * SS + dx) * 3 + ch];
          out[(y * this.w + x) * 3 + ch] = Math.max(0, Math.min(255, Math.round(s / (SS * SS))));
        }
      }
    }
    return out;
  }
}

const hex = (h) => [parseInt(h.slice(1, 3), 16), parseInt(h.slice(3, 5), 16), parseInt(h.slice(5, 7), 16)];
const mix = (a, b, t) => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
function stops(list) {
  const s = list.map(([o, c]) => [o, hex(c)]);
  return (t) => {
    t = Math.max(0, Math.min(1, t));
    for (let k = 1; k < s.length; k++) if (t <= s[k][0]) return mix(s[k - 1][1], s[k][1], (t - s[k - 1][0]) / (s[k][0] - s[k - 1][0] || 1));
    return s[s.length - 1][1];
  };
}

// --------------------------------------------------------------- stroke font

const G = {
  A: [[[0, 6], [0, 2], [1, 0], [3, 0], [4, 2], [4, 6]], [[0, 3.6], [4, 3.6]]],
  B: [[[0, 3], [3, 3], [4, 4], [4, 5], [3, 6], [0, 6], [0, 0], [3, 0], [4, 1], [4, 2], [3, 3]]],
  C: [[[4, 0], [1, 0], [0, 1], [0, 5], [1, 6], [4, 6]]],
  D: [[[0, 0], [3, 0], [4, 1], [4, 5], [3, 6], [0, 6], [0, 0]]],
  E: [[[4, 0], [0, 0], [0, 6], [4, 6]], [[0, 3], [3, 3]]],
  F: [[[4, 0], [0, 0], [0, 6]], [[0, 3], [3, 3]]],
  G: [[[4, 1], [3, 0], [1, 0], [0, 1], [0, 5], [1, 6], [3, 6], [4, 5], [4, 3.2], [2.2, 3.2]]],
  H: [[[0, 0], [0, 6]], [[4, 0], [4, 6]], [[0, 3], [4, 3]]],
  I: [[[1, 0], [3, 0]], [[2, 0], [2, 6]], [[1, 6], [3, 6]]],
  J: [[[4, 0], [4, 5], [3, 6], [1, 6], [0, 5]]],
  K: [[[0, 0], [0, 6]], [[4, 0], [0, 3.6]], [[1.4, 2.6], [4, 6]]],
  L: [[[0, 0], [0, 6], [4, 6]]],
  M: [[[0, 6], [0, 0], [2, 3], [4, 0], [4, 6]]],
  N: [[[0, 6], [0, 0], [4, 6], [4, 0]]],
  O: [[[1, 0], [3, 0], [4, 1], [4, 5], [3, 6], [1, 6], [0, 5], [0, 1], [1, 0]]],
  P: [[[0, 6], [0, 0], [3, 0], [4, 1], [4, 2], [3, 3], [0, 3]]],
  Q: [[[1, 0], [3, 0], [4, 1], [4, 5], [3, 6], [1, 6], [0, 5], [0, 1], [1, 0]], [[2.6, 4.6], [4, 6]]],
  R: [[[0, 6], [0, 0], [3, 0], [4, 1], [4, 2], [3, 3], [0, 3]], [[2, 3], [4, 6]]],
  S: [[[4, 1], [3, 0], [1, 0], [0, 1], [0, 2], [1, 3], [3, 3], [4, 4], [4, 5], [3, 6], [1, 6], [0, 5]]],
  T: [[[0, 0], [4, 0]], [[2, 0], [2, 6]]],
  U: [[[0, 0], [0, 5], [1, 6], [3, 6], [4, 5], [4, 0]]],
  V: [[[0, 0], [2, 6], [4, 0]]],
  W: [[[0, 0], [1, 6], [2, 2.6], [3, 6], [4, 0]]],
  X: [[[0, 0], [4, 6]], [[4, 0], [0, 6]]],
  Y: [[[0, 0], [2, 3], [4, 0]], [[2, 3], [2, 6]]],
  Z: [[[0, 0], [4, 0], [0, 6], [4, 6]]],
  0: [[[1, 0], [3, 0], [4, 1], [4, 5], [3, 6], [1, 6], [0, 5], [0, 1], [1, 0]], [[3.2, 1.2], [0.8, 4.8]]],
  4: [[[3, 6], [3, 0], [0, 4], [4, 4]]],
  '.': [[[2, 5.7], [2, 6]]],
  ',': [[[2, 5.5], [1.4, 7]]],
  '-': [[[1, 3.2], [3, 3.2]]],
  '/': [[[4, 0], [0, 6]]],
  ':': [[[2, 1.7], [2, 2]], [[2, 5.7], [2, 6]]],
};

function textPolys(str, x, y, size, weight) {
  // size: cap height in pixels. Returns quads (one polygon per segment).
  const u = size / 6;
  const hw = (weight * u) / 2;
  const polys = [];
  let cx = x;
  for (const ch of str.toUpperCase()) {
    if (ch === ' ') {
      cx += u * 3.2;
      continue;
    }
    const g = G[ch];
    if (!g) {
      cx += u * 5.4;
      continue;
    }
    for (const line of g) {
      for (let k = 0; k < line.length - 1; k++) {
        const ax = cx + line[k][0] * u;
        const ay = y + line[k][1] * u;
        const bx = cx + line[k + 1][0] * u;
        const by = y + line[k + 1][1] * u;
        let dx = bx - ax;
        let dy = by - ay;
        const len = Math.hypot(dx, dy) || 1;
        dx /= len;
        dy /= len;
        const nx = -dy * hw;
        const ny = dx * hw;
        const startCap = k === 0 ? hw : 0;
        const endCap = k === line.length - 2 ? hw : 0;
        const ex = dx * startCap;
        const ey = dy * startCap;
        const fx = dx * endCap;
        const fy = dy * endCap;
        polys.push([
          [ax - ex + nx, ay - ey + ny],
          [bx + fx + nx, by + fy + ny],
          [bx + fx - nx, by + fy - ny],
          [ax - ex - nx, ay - ey - ny],
        ]);
      }
      for (let k = 1; k < line.length - 1; k++) {
        const vx = cx + line[k][0] * u;
        const vy = y + line[k][1] * u;
        const oct = [];
        for (let a = 0; a < 8; a++) oct.push([vx + Math.cos((a * Math.PI) / 4 + Math.PI / 8) * hw * 1.04, vy + Math.sin((a * Math.PI) / 4 + Math.PI / 8) * hw * 1.04]);
        polys.push(oct);
      }
    }
    cx += u * 5.4;
  }
  return { polys, width: cx - x };
}

function drawText(cv, str, x, y, size, weight, color, track = 0) {
  // Each segment is covered separately and OR-ed, so overlaps never cancel.
  const u = size / 6;
  let cx = x;
  for (const ch of str) {
    const { polys } = textPolys(ch, cx, y, size, weight);
    let bb = null;
    for (const p of polys) {
      const b = cv.cover([p]);
      bb = bb ? [Math.min(bb[0], b[0]), Math.min(bb[1], b[1]), Math.max(bb[2], b[2]), Math.max(bb[3], b[3])] : b;
    }
    if (bb) cv.paint(bb, typeof color === 'function' ? color : () => color);
    cx += (ch === ' ' ? u * 3.2 : u * 5.4) + track;
  }
}

/** Renders the 1200 x 630 social card. Returns a PNG buffer. */
export function ogPng(tagA, tagB) {
  const W = 1200;
  const H = 630;
  const cv = new Canvas(W, H);
  const bg = hex(BRAND.night);
  const gold = hex(BRAND.gold);
  cv.shade((x, y) => {
    if (x % 50 < 1 || y % 50 < 1) return mix(bg, [150, 172, 214], 0.06);
    return bg;
  });
  // Mark and wordmark: same layout as ogSvg (OG in art.mjs). Flat fills only.
  const at = (ox, oy, s) => (polys) => polys.map((p) => p.map(([px, py]) => [ox + px * s, oy + py * s]));
  const M = at(OG.mx, OG.my, OG.ms);
  cv.fill(M(parsePath(MARK.wings)), gold);
  cv.fill(M(parsePath(MARK.blade)), hex(BRAND.cyan));
  cv.fill(at(OG.wx, OG.wy, OG.wh / 40)(parsePath(WORDMARK)), hex(BRAND.frost));
  [tagA, ...wrapWords(tagB)].forEach((s, k) => drawText(cv, s.toUpperCase(), OG.wx + 2, OG.ty - 22 + k * OG.lh, 20, 0.9, k ? gold : hex(BRAND.frost), 1.5));
  cv.fill([[[OG.wx, OG.ty + 2 * OG.lh + 40], [OG.wx + 64, OG.ty + 2 * OG.lh + 40], [OG.wx + 64, OG.ty + 2 * OG.lh + 44], [OG.wx, OG.ty + 2 * OG.lh + 44]]], gold);
  return encodePng(W, H, cv.toRgb());
}
