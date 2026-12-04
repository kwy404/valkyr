import { createHmac, timingSafeEqual } from 'node:crypto';

// header: the Valkyr-Signature value. body: the raw request bytes (Buffer).
export function verifyValkyr(secret, header, body, toleranceMs = 5 * 60 * 1000) {
  const parts = header.split(',').map((p) => p.trim().split('='));
  const t = parts.find(([k]) => k === 't')?.[1];
  const sigs = parts.filter(([k]) => k === 'v1').map(([, v]) => v);
  if (!t || !/^\d+$/.test(t) || sigs.length === 0) return false;
  if (Math.abs(Date.now() - Number(t)) > toleranceMs) return false;
  const expected = createHmac('sha256', secret).update(`${t}.`).update(body).digest();
  return sigs.some((hex) => {
    const got = Buffer.from(hex, 'hex');
    return got.length === expected.length && timingSafeEqual(got, expected);
  });
}
