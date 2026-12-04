// PNG text chunks for the social card. docs/og.png is drawn from og.svg by
// scripts/render-og.mjs (it needs the site fonts, so a browser draws it) and
// kept in site/art/og.png with a stamp of the SVG it came from; the build
// compares that stamp with the og.svg it makes, so a stale card is caught.
import { createHash } from 'node:crypto';

const KEY = 'valkyr-og-source';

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

/** Short hash of the SVG source of the card. */
export const ogStamp = (svg) => createHash('sha256').update(svg).digest('hex').slice(0, 24);

/** Returns `png` with every text chunk dropped and the stamp added after IHDR. */
export function stampPng(png, stamp) {
  const parts = [png.subarray(0, 8)];
  let i = 8;
  while (i < png.length) {
    const len = png.readUInt32BE(i);
    const type = png.toString('ascii', i + 4, i + 8);
    const end = i + 12 + len;
    if (!/^(tEXt|iTXt|zTXt|tIME)$/.test(type)) parts.push(png.subarray(i, end));
    if (type === 'IHDR') parts.push(chunk('tEXt', Buffer.from(`${KEY}\0${stamp}`, 'latin1')));
    i = end;
  }
  return Buffer.concat(parts);
}

/** The stamp written by stampPng, or ''. */
export function readStamp(png) {
  let i = 8;
  while (png && i < png.length) {
    const len = png.readUInt32BE(i);
    if (png.toString('ascii', i + 4, i + 8) === 'tEXt') {
      const [k, v] = png.toString('latin1', i + 8, i + 8 + len).split('\0');
      if (k === KEY) return v;
    }
    i += 12 + len;
  }
  return '';
}
