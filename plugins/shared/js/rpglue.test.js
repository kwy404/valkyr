'use strict';
const test = require('node:test');
const assert = require('node:assert');
const { createRp } = require('./rpglue');

test('glue: honeypot, economy, verdicts, discord in Portuguese', async () => {
  const kicked = [], alerts = [], posts = [];
  const P = { name: 'Tester', pos: { x: 0, y: 0, z: 0 } };
  const adapter = {
    players: () => [P], account: () => 'social:1', nameOf: (p) => p.name, kick: (p, m) => kicked.push(m), position: (p) => p.pos,
    health: () => 200, maxHealth: () => 200, armour: () => 0, inVehicle: () => false, ping: () => 30, isAdmin: () => false,
    notify: () => {}, identifiers: () => ['social:1'], log: () => {},
  };
  const rp = createRp(adapter, { banFile: 'test-bans.json', discord: { webhook: 'http://x/y', minIntervalMs: 1 }, valkyr: { signingSecret: 's' } }, {
    transport: async (m, u, h, b) => { posts.push({ m, u, b }); return { status: 200, body: '{"accepted":1,"verdicts":[{"player":' + require('./valkyr').fnv1a64('rp:social:1') + ',"action":"kick","reason":"aim"}]}' }; },
    discordSend: (b) => alerts.push(JSON.parse(b)),
  });
  rp.firewall.check(P, 'valkyr:bait:giveMoney', [1]);
  assert.strictEqual(kicked.length, 0); // localEnforce is off by default
  assert.strictEqual(alerts[0].embeds[0].title, 'Alerta Valkyr');
  rp.onEconomy(P, 'cash', 90000, 90000, 'job police');
  await rp.client.flush();
  const body = posts.find((x) => x.m === 'POST').b;
  assert.ok(body.includes('"rp:honeypot"') && body.includes('"resource":"cash"'));
  assert.strictEqual(rp.checkBan(P), null);
  rp.cfg.valkyr.enforce = true; rp.client.o.enforce = true;
  rp.client._handleVerdicts([{ player: rp.id(P), action: 'kick', reason: 'aim2' }]);
  assert.strictEqual(kicked.length, 1);
  require('fs').rmSync('test-bans.json', { force: true });
});
