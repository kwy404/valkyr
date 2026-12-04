'use strict';
const test = require('node:test');
const assert = require('node:assert');
const { createAdapter } = require('../adapter');
const { signHeader } = require('../valkyr');

function fake() {
  const log = [];
  const clients = [];
  const make = (o) => {
    const c = { o, log, spawn: (...a) => log.push(['spawn', ...a]), frame: (...a) => log.push(['frame', ...a]),
      shot: (...a) => log.push(['shot', ...a]), counter: (...a) => log.push(['counter', ...a]), chat: (...a) => log.push(['chat', ...a]),
      economy: (...a) => log.push(['economy', ...a]), ping: (...a) => log.push(['ping', ...a]), endMatch: () => log.push(['end']) };
    clients.push(c);
    return c;
  };
  return { log, clients, make };
}

test('maps events, ids and one client per match', () => {
  const f = fake();
  const a = createAdapter({}, { makeClient: f.make, post: () => {} });
  assert.strictEqual(a.handle('m1', { type: 'join', player: '76561198000000001', x: 1 }).status, 202);
  a.handle('m1', { type: 'position', player: 'alice', pos: { x: 1, y: 2, z: 3 } });
  a.handle('m1', { type: 'kill', player: 'alice' });
  a.handle('m2', { type: 'chat', player: 'bob', length: 5 });
  assert.strictEqual(f.clients.length, 2);
  assert.strictEqual(f.log[0][1], 76561198000000001n);
  assert.strictEqual(typeof f.log[1][1], 'bigint');
  assert.strictEqual(a.handle('m1', { type: 'nope', player: 'x' }).status, 400);
  assert.strictEqual(a.handle('m1', { type: 'end' }).status, 202);
  assert.strictEqual(a.handle('m1', { type: 'chat', player: 'a' }).status, 409);
});

test('tournament roster alert, verdict forwarding', () => {
  const f = fake();
  const posts = [];
  const a = createAdapter({ discord_webhook: 'http://d', actions_webhook: 'http://a', locale: 'pt', tournament: { enabled: true, rosters: { fin: ['1'] } } },
    { makeClient: f.make, post: (u, b) => posts.push([u, b]) });
  a.handle('fin', { type: 'join', player: '2' });
  assert.ok(posts[0][1].content.includes('fora da lista'));
  f.clients[0].o.onVerdict({ player: 7, action: 'ban', reason: 'aim' }, { enforce: true });
  assert.ok(posts.some((p) => p[0] === 'http://a' && p[1].action === 'ban' && p[1].player === '7'));
  assert.ok(posts.some((p) => p[0] === 'http://d' && p[1].content.includes('acao ban')));
});

test('http handler checks signature', async () => {
  const f = fake();
  const a = createAdapter({ hook_secret: 's3' }, { makeClient: f.make, post: () => {} });
  const server = require('node:http').createServer(a.handler);
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  const port = server.address().port;
  const send = (headers) => new Promise((resolve) => {
    const body = JSON.stringify({ type: 'join', player: '5' });
    const req = require('node:http').request({ port, host: '127.0.0.1', path: '/hook/m9', method: 'POST', headers }, (res) => { res.resume(); res.on('end', () => resolve(res.statusCode)); });
    req.end(body);
  });
  assert.strictEqual(await send({}), 401);
  const body = JSON.stringify({ type: 'join', player: '5' });
  assert.strictEqual(await send({ 'x-league-signature': signHeader('s3', Date.now(), body) }), 202);
  server.close();
});
