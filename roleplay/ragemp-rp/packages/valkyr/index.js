'use strict';
// Valkyr for RAGE:MP roleplay servers. Name this package so it loads before your gamemode
// (packages load in folder order, "valkyr" before "rp"): it wraps the handlers of events that have
// a rule in config.json so forged arguments never reach them.
const fs = require('fs');
const path = require('path');
const { createRp } = require('./rpglue.js');

const cfg = JSON.parse(fs.readFileSync(path.join(__dirname, 'config.json'), 'utf8'));
cfg.banFile = path.join(__dirname, 'valkyr-bans.json');
const ENGINE = new Set(['playerJoin', 'playerQuit', 'playerDeath', 'playerChat', 'playerDamage', 'playerReady', 'playerSpawn', 'packagesLoaded']);

const adapter = {
  name: 'ragemp',
  players: () => mp.players.toArray(),
  account: (p) => `${p.rgscId || p.socialClub || p.serial || p.id}`,
  nameOf: (p) => p.name,
  kick: (p, msg) => p.kick(msg),
  position: (p) => ({ x: p.position.x, y: p.position.y, z: p.position.z }),
  health: (p) => p.health,
  maxHealth: () => 100,
  armour: (p) => p.armour,
  inVehicle: (p) => !!p.vehicle,
  ping: (p) => p.ping,
  isAdmin: (p) => !!(p.getVariable && p.getVariable('valkyrAdmin')),
  notify: (p, msg) => p.outputChatBox(msg),
  identifiers: (p) => [`rgsc:${p.rgscId}`, `sc:${p.socialClub}`, `serial:${p.serial}`],
  setBucket: (p, n) => { p.dimension = n; },
  log: (m) => console.log(m),
};

const rp = createRp(adapter, cfg);

// Wrap handlers of events that have a rule. The first argument of a RAGE:MP handler is the player.
const origAdd = mp.events.add.bind(mp.events);
const guarded = new Set([...Object.keys(rp.cfg.firewall.events), ...Object.keys(rp.cfg.firewall.monitor)]);
mp.events.add = function (name, fn) {
  if (typeof name === 'string' && guarded.has(name) && !ENGINE.has(name) && typeof fn === 'function') {
    return origAdd(name, (player, ...args) => (rp.firewall.check(player, name, args).ok ? fn(player, ...args) : undefined));
  }
  return origAdd(name, fn);
};
const origObj = mp.events.add;
mp.events.add = function (a, b) {
  if (a && typeof a === 'object') { for (const k of Object.keys(a)) origObj.call(mp.events, k, a[k]); return undefined; }
  return origObj.call(mp.events, a, b);
};

mp.events.add('playerJoin', (p) => {
  const why = rp.checkBan(p);
  if (why) { p.kick(why); return; }
  rp.onJoin(p);
});
mp.events.add('playerQuit', (p) => rp.onLeave(p));
mp.events.add('playerDeath', (victim, reason, killer) => rp.onKill(killer || null, victim));
mp.events.add('playerChat', (p, text) => rp.onChat(p, text));
mp.events.add('playerSpawn', (p) => rp.authorizeMove(p));
mp.events.add('playerDamage', (p, healthLoss, armorLoss) => { if (healthLoss > 0) rp.state.damageTaken(rp.id(p), healthLoss); });

// Hooks other packages call: mp.events.call('valkyr:economy', player, 'cash', 100, 5100, 'reason')
mp.events.add('valkyr:economy', (p, account, delta, balance, reason) => rp.onEconomy(p, account, delta, balance, reason));
mp.events.add('valkyr:item', (p, item, count, action, reason) => rp.onItem(p, item, count, action, reason));
mp.events.add('valkyr:balance', (p, account, real) => rp.onBalance(p, account, real));

for (const name of rp.cfg.firewall.honeypots) origAdd(name, (p) => rp.firewall.hit(p, name));

global.valkyr = rp;
rp.start();
console.log(`[valkyr] started, enforce=${rp.cfg.valkyr.enforce}, localEnforce=${rp.cfg.localEnforce}`);
