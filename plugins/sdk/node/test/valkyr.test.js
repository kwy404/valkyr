'use strict';
const test = require('node:test');
const assert = require('node:assert');
const v = require('../valkyr');

test('fnv1a64 vectors', () => {
  assert.strictEqual(v.fnv1a64('valkyr').toString(), '10993481095083297986');
  assert.strictEqual(v.fnv1a64('').toString(), '14695981039346656037');
});

test('signature vector and verify', () => {
  const body = '{"id":"evt_1","type":"verdict","created_ms":1,"data":{}}';
  const h = v.signHeader('my-shared-secret', 1700000000000, body);
  assert.strictEqual(h, 't=1700000000000,v1=6afdb0aedcdad0a878345d218ace04b398d65bee1339fe40a57f9f9b7168c542');
  assert.ok(v.verifySignature('my-shared-secret', h, body, 1700000001000));
  assert.ok(!v.verifySignature('my-shared-secret', h, body + ' ', 1700000001000));
  assert.ok(!v.verifySignature('my-shared-secret', h, body, 1700000000000 + 400000));
  assert.ok(!v.verifySignature('other', h, body, 1700000001000));
});

test('big ids stay exact', () => {
  const id = 76561198000000001n;
  const s = v.toJson({ player: new v.U64(id), n: 1 });
  assert.strictEqual(s, '{"player":76561198000000001,"n":1}');
  assert.strictEqual(v.parseJson('{"player":76561198000000001}').player, '76561198000000001');
});

test('batching, rate limit, signing, retry and verdicts', async () => {
  let clock = 1000000;
  const calls = [];
  const verdicts = [];
  let fail = 1;
  const c = new v.ValkyrClient({
    apiKey: 'k', signingSecret: 's', matchId: 'm1', batchSize: 3, retryBaseMs: 1, frameHz: 2, now: () => clock,
    transport: async (method, url, headers, body) => {
      if (fail > 0 && method === 'POST') { fail -= 1; return { status: 503, body: '' }; }
      calls.push({ method, url, headers, body });
      if (method === 'GET') return { status: 200, body: '{"actions":[{"id":5,"player":76561198000000001,"action":"kick","reason":"r"}],"cursor":5}' };
      return { status: 200, body: '{"accepted":3,"verdicts":[{"player":7,"action":"log"},{"player":7,"action":"shadow_queue","reason":"x","server_time_ms":1}]}' };
    },
    onVerdict: (vd, ctx) => verdicts.push([vd, ctx]),
  });
  assert.ok(c.frame(7, { x: 0, y: 0, z: 0 }, 0, 0, true, false));
  assert.ok(!c.frame(7, { x: 0, y: 0, z: 0 }, 0, 0, true, false)); // 2 Hz: too soon
  clock += 600;
  assert.ok(c.frame(7, { x: 1, y: 0, z: 0 }, 0, 0, true, false));
  c.chat(7, 12);
  await c.flush();
  const posts = calls.filter((x) => x.method === 'POST');
  assert.strictEqual(posts.length, 1); // first attempt failed once and was retried
  assert.ok(posts[0].url.endsWith('/v1/matches/m1/events'));
  assert.ok(v.verifySignature('s', posts[0].headers['Valkyr-Signature'], posts[0].body, clock + 5, 60000));
  const parsed = JSON.parse(posts[0].body);
  assert.strictEqual(parsed.events[0].type, 'frame');
  assert.strictEqual(parsed.events[1].seq, 1);
  assert.strictEqual(parsed.events[2].resource, 'chat_messages');
  assert.strictEqual(verdicts.length, 1); // log is below min_action, shadow_queue passes
  assert.strictEqual(verdicts[0][0].action, 'shadow_queue');
  assert.strictEqual(verdicts[0][1].enforce, false);
  await c.poll();
  assert.strictEqual(verdicts[verdicts.length - 1][0].action, 'kick');
  assert.strictEqual(verdicts[verdicts.length - 1][0].player, '76561198000000001');
  assert.strictEqual(c.cursor, 5);
});

test('queue is bounded', () => {
  const c = new v.ValkyrClient({ maxQueue: 2, batchSize: 100, transport: async () => ({ status: 200, body: '{}' }) });
  for (let i = 0; i < 5; i++) c.item(i, 'create');
  assert.strictEqual(c.queue.length, 2);
  assert.strictEqual(c.dropped, 3);
});

test('onDrop and requeue keep events across an outage', async () => {
  const stored = [];
  let up = false;
  const posts = [];
  const c = new v.ValkyrClient({
    apiKey: 'k', matchId: 'm', maxAttempts: 2, retryBaseMs: 1, frameHz: 100,
    onDrop: (events, reason) => stored.push({ reason, json: v.toJson(events) }),
    transport: async (method, url, headers, body) => {
      if (!up) throw new Error('down');
      posts.push(body);
      return { status: 200, body: '{"accepted":1,"verdicts":[]}' };
    },
  });
  c.chat(76561198000000001n, 3);
  await c.flush();
  assert.strictEqual(stored.length, 1);
  assert.strictEqual(stored[0].reason, 'unreachable');
  up = true;
  assert.strictEqual(c.requeue(stored[0].json), 1);
  await c.flush();
  assert.strictEqual(posts.length, 1);
  assert.ok(posts[0].includes('"player":76561198000000001'));
});
