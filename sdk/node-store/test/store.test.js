'use strict';
// Uses a real SQLite database through Kastor (node:sqlite). Run `npm run build` first.
const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { createStore, attachToClient, parseConnectionString, MemoryStore } = require('../dist');
const sdk = require('../../node/valkyr.js');

const tmp = () => path.join(fs.mkdtempSync(path.join(os.tmpdir(), 'valkyr-store-')), 'valkyr.db');

test('connection strings: oxmysql style and urls', () => {
  assert.strictEqual(parseConnectionString('user=root;password=p@ss;host=db;port=3307;database=es_extended'), 'mysql://root:p%40ss@db:3307/es_extended');
  assert.strictEqual(parseConnectionString('mysql://a:b@h:3306/d?charset=utf8mb4'), 'mysql://a:b@h:3306/d?charset=utf8mb4');
});

test('no database configured: memory fallback with a clear log line', async () => {
  const logs = [];
  const s = await createStore({ log: (m) => logs.push(m) });
  assert.strictEqual(s.kind, 'memory');
  assert.strictEqual(s.persistent, false);
  assert.ok(logs[0].includes('no database configured'));
  await s.addBan({ player: 76561198000000001n, reason: 'aim', minutes: 5 });
  assert.strictEqual(s.peekBan('76561198000000001').reason, 'aim');
  assert.strictEqual(s.peekBan('1'), null);
});

test('missing driver: memory fallback, never throws', async () => {
  const logs = [];
  const s = await createStore({ url: 'mariadb://u:p@127.0.0.1:1/x', log: (m) => logs.push(m) });
  assert.strictEqual(s.kind, 'memory');
  assert.ok(logs.some((m) => m.includes('mariadb')));
});

test('sqlite through kastor: bans, trust, queue, expiry', async () => {
  const logs = [];
  const s = await createStore({ url: 'sqlite::memory:', log: (m) => logs.push(m) });
  assert.strictEqual(s.kind, 'kastor');
  assert.strictEqual(s.dialect, 'sqlite');
  await s.addBan({ player: 76561198000000001n, reason: 'valkyr ban' });
  await s.addBan({ player: '2', reason: 'short', minutes: 0.001 });
  assert.ok(s.peekBan('76561198000000001'));
  assert.ok(s.peekBan('2'));
  await new Promise((r) => setTimeout(r, 120));
  assert.strictEqual(s.peekBan('2'), null);
  assert.strictEqual((await s.listBans()).length, 1);
  assert.strictEqual(await s.removeBan('76561198000000001'), 1);
  assert.strictEqual(s.peekBan('76561198000000001'), null);

  await s.saveTrust('7', { trust: 55, probability: 0.4, action: 'review' });
  await s.saveTrust('7', { trust: 40 });
  const t = await s.getTrust('7');
  assert.strictEqual(t.trust, 40);
  assert.strictEqual(t.probability, 0.4);
  assert.strictEqual(t.lastAction, 'review');

  await s.queuePush('m1', '[{"type":"chat","player":76561198000000001}]');
  await s.queuePush('m1', [{ type: 'chat', player: 5 }]);
  assert.strictEqual(await s.queueSize(), 2);
  const taken = await s.queueTake(10);
  assert.strictEqual(taken.length, 2);
  assert.ok(taken[0].payload.includes('76561198000000001')); // 64 bit id stays exact
  await s.queueDone([taken[0].id]);
  assert.strictEqual(await s.queueSize(), 1);
  assert.deepStrictEqual(logs.filter((m) => m.includes('failed')), []);
  await s.close();
});

test('data survives a restart and migrations are idempotent', async () => {
  const file = tmp();
  let s = await createStore({ url: 'sqlite:' + file });
  await s.addBan({ player: '99', reason: 'persisted' });
  await s.saveTrust('99', { trust: 12, action: 'ban' });
  await s.queuePush('m', '[{"type":"chat","player":99}]');
  await s.close();
  s = await createStore({ url: 'sqlite:' + file });
  assert.strictEqual(s.kind, 'kastor');
  assert.strictEqual(s.peekBan('99').reason, 'persisted');
  assert.strictEqual((await s.getTrust('99')).trust, 12);
  assert.strictEqual((await s.queueTake(5)).length, 1);
  await s.close();
});

test('queue is capped, oldest dropped first', async () => {
  const s = await createStore({ url: 'sqlite::memory:', maxQueueRows: 3 });
  for (let i = 0; i < 6; i++) await s.queuePush('m', JSON.stringify([{ n: i }]));
  const rows = await s.queueTake(10);
  assert.strictEqual(rows.length, 3);
  assert.ok(rows[0].payload.includes('"n":3'));
  await s.close();
});

test('database failure degrades to memory and keeps working', async () => {
  const logs = [];
  const s = await createStore({ url: 'sqlite::memory:', log: (m) => logs.push(m) });
  await s.close(); // the database is now unusable
  await s.addBan({ player: '5', reason: 'x' });
  await s.addBan({ player: '6', reason: 'y' });
  assert.ok(s.peekBan('5'));
  assert.strictEqual(logs.filter((m) => m.includes('continuing from memory')).length, 1); // logged once
  await s.queuePush('m', '[{"a":1}]');
  assert.strictEqual((await s.queueTake(5)).length, 1);
});

test('attachToClient stores undelivered events and replays them, trust and bans follow verdicts', async () => {
  const store = await createStore({ url: 'sqlite::memory:' });
  let up = false;
  const posts = [];
  const client = new sdk.ValkyrClient({
    apiKey: 'k', matchId: 'm1', maxAttempts: 2, retryBaseMs: 1, enforce: true, allowBan: true, minAction: 'log',
    transport: async (method, url, headers, body) => {
      if (!up) throw new Error('down');
      if (method === 'POST') posts.push(body);
      return { status: 200, body: '{"accepted":1,"verdicts":[{"player":76561198000000001,"action":"ban","probability":0.97,"trust":3,"reason":"aim"}]}' };
    },
  });
  const att = attachToClient(client, store, sdk, { replayEveryMs: 0 });
  client.chat(76561198000000001n, 4);
  await client.flush();
  assert.strictEqual(await store.queueSize(), 1);
  up = true;
  assert.strictEqual(await att.replay(), 1);
  assert.strictEqual(posts.length, 1);
  assert.ok(posts[0].includes('"player":76561198000000001'));
  assert.strictEqual(await store.queueSize(), 0);
  const t = await store.getTrust('76561198000000001');
  assert.strictEqual(t.lastAction, 'ban');
  assert.strictEqual(t.trust, 3);
  await new Promise((r) => setTimeout(r, 20));
  assert.ok(store.peekBan('76561198000000001'));
  att.stop();
  await store.close();
});

test('memory store keeps the same contract', async () => {
  const s = new MemoryStore(2, 1000, () => 5000);
  await s.queuePush('m', [{ a: 1 }]);
  await s.queuePush('m', [{ a: 2 }]);
  await s.queuePush('m', [{ a: 3 }]);
  assert.strictEqual((await s.queueTake(10)).length, 2);
});
