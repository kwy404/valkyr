'use strict';
const test = require('node:test');
const assert = require('node:assert');
const { Firewall, State, Economy } = require('./rp');

test('firewall', () => {
  let clock = 1000, hits = 0, strikes = 0;
  const fw = new Firewall({ now: () => clock, onHoneypot: () => { hits += 1; }, onStrikes: () => { strikes += 1; }, strikesLimit: 3, playerPos: () => ({ x: 100, y: 0, z: 0 }) });
  fw.rule('shop:buy', { args: [{ t: 'string', oneOf: ['bread'] }, { t: 'number', int: true, min: 1, max: 10 }], rate: { max: 2, perMs: 1000 }, near: { x: 0, y: 0, z: 0, r: 5 } });
  fw.rule('job:pay', { args: [{ t: 'number', min: 0, max: 500 }], rate: { max: 2, perMs: 1000 } });
  fw.honeypot('bait:money');
  assert.ok(fw.check(1, 'job:pay', [100]).ok);
  assert.ok(!fw.check(1, 'job:pay', [100000]).ok);
  assert.ok(!fw.check(1, 'job:pay', ['100']).ok);
  assert.ok(!fw.check(1, 'job:pay', [NaN]).ok);
  assert.ok(!fw.check(2, 'shop:buy', ['bread', 1]).ok); // 100 m away
  assert.ok(strikes >= 1);
  assert.ok(!fw.check(3, 'bait:money', [1]).ok);
  assert.strictEqual(hits, 1);
  assert.ok(fw.check(4, 'job:pay', [10]).ok && fw.check(4, 'job:pay', [10]).ok);
  assert.ok(!fw.check(4, 'job:pay', [10]).ok);
  clock += 1500;
  assert.ok(fw.check(4, 'job:pay', [10]).ok);
  assert.strictEqual(fw.wrap('job:pay', (s, n) => n * 2)(5, 20), 40);
});

test('state and economy', () => {
  const st = new State({ blacklist: { vehicle: ['rhino'], weapon: ['WEAPON_RPG'], explosion: [] } });
  const snap = (t, x, e) => Object.assign({ t, pos: { x, y: 0, z: 0 }, health: 200, maxHealth: 200, armor: 0 }, e);
  assert.strictEqual(st.observe(1, snap(0, 0)).length, 0);
  assert.strictEqual(st.observe(1, snap(1000, 400))[0].rule, 'state.teleport');
  st.authorizeMove(1, 2000);
  assert.strictEqual(st.observe(1, snap(2500, 5000)).length, 0);
  assert.strictEqual(st.observe(2, snap(0, 0, { invincible: true })).length, 1);
  let n = 0;
  for (let i = 0; i < 7; i++) n += st.observe(4, { t: i * 1000, pos: { x: i * 6, y: 0, z: 50 }, onGround: false, health: 200, maxHealth: 200 }).filter((f) => f.rule === 'state.noclip').length;
  assert.ok(n >= 1);
  assert.strictEqual(st.spawn(6, 'vehicle', 'rhino', 0)[0].rule, 'entity.blacklisted_model');
  let last;
  for (let i = 1; i <= 8; i++) last = st.explosion(8, 2, i * 100);
  assert.strictEqual(last[0].rule, 'entity.explosion_rate');
  assert.strictEqual(st.weaponFired(9, 'WEAPON_X', new Set(['WEAPON_PISTOL']))[0].rule, 'weapon.not_owned');
  const eco = new Economy({ jobPayoutCap: { police: 3000 }, blacklistedItems: ['weapon_rpg'] });
  const f = eco.change(1, 'cash', 90000, 90000, 'job police');
  assert.ok(f.some((x) => x.rule === 'economy.gain_event') && f.some((x) => x.rule === 'economy.job_payout'));
  assert.strictEqual(eco.addItem(1, 'WEAPON_RPG', 1, false)[0].rule, 'economy.blacklisted_item');
  eco.poll(1, 'bank', 100);
  assert.strictEqual(eco.poll(1, 'bank', 900000)[0].rule, 'economy.unexplained');
});
