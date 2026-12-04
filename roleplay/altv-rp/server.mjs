// Valkyr for alt:V roleplay servers. Server side only: all checks read what the server knows.
// Other resources report economy changes with alt.emit('valkyr:economy', player, account, delta, balance, reason),
// items with alt.emit('valkyr:item', player, item, count, 'add'|'remove', reason) and guard their client
// events with the exported guard(): see README.
import * as alt from 'alt-server';
import fs from 'fs';
import rpglue from './rpglue.js';

const cfg = JSON.parse(fs.readFileSync(new URL('./config.json', import.meta.url), 'utf8'));
const hash = (s) => (typeof alt.hash === 'function' ? alt.hash(s) : s);

const adapter = {
  name: 'altv',
  players: () => alt.Player.all,
  account: (p) => `${p.socialID || p.hwidHash || p.id}`,
  nameOf: (p) => p.name,
  kick: (p, msg) => p.kick(msg),
  position: (p) => ({ x: p.pos.x, y: p.pos.y, z: p.pos.z }),
  health: (p) => p.health,
  maxHealth: (p) => p.maxHealth,
  armour: (p) => p.armour,
  inVehicle: (p) => !!p.vehicle,
  ping: (p) => p.ping,
  isAdmin: (p) => !!(p.getMeta && p.getMeta('valkyr:admin')),
  notify: (p, msg) => alt.emitClient(p, 'chat:message', 'Valkyr', msg),
  identifiers: (p) => [`social:${p.socialID}`, `hwid:${p.hwidHash}`, `discord:${p.discordID}`].filter((x) => !x.endsWith(':undefined') && !x.endsWith(':0')),
  setBucket: (p, n) => { p.dimension = n; },
  log: (m) => alt.log(m),
};

const rp = rpglue.createRp(adapter, cfg);

alt.on('playerConnect', (p) => {
  const why = rp.checkBan(p);
  if (why) { p.kick(why); return; }
  rp.onJoin(p);
});
alt.on('playerDisconnect', (p) => rp.onLeave(p));
alt.on('playerDeath', (victim, killer) => rp.onKill(killer instanceof alt.Player ? killer : null, victim));
alt.on('weaponDamage', (source, target, weapon, damage) => {
  if (!(source instanceof alt.Player)) return;
  rp.onShot(source, { weapon: weapon >>> 0, target: target instanceof alt.Player ? target : null, damage });
  if (!rp.onWeapon(source, weapon >>> 0, null)) return false;
});
alt.on('explosion', (source, type) => {
  if (source instanceof alt.Player && !rp.onExplosion(source, type)) return false;
});
alt.on('playerSpawn', (p) => rp.authorizeMove(p));

// Hooks other resources call.
alt.on('valkyr:economy', (p, account, delta, balance, reason) => rp.onEconomy(p, account, delta, balance, reason));
alt.on('valkyr:item', (p, item, count, action, reason) => rp.onItem(p, item, count, action, reason));
alt.on('valkyr:balance', (p, account, real) => rp.onBalance(p, account, real));
alt.on('valkyr:authorizeMove', (p, ms) => rp.authorizeMove(p, ms));

// Decoy client events: only cheat menus call them.
for (const name of rp.cfg.firewall.honeypots) alt.onClient(name, (p) => rp.firewall.hit(p, name));

// Guarded client events from the config (rules) are registered here as examples of the pattern:
// alt.onClient('shop:buy', rp.guard('shop:buy', (p, item, count) => { ... }));
export const guard = rp.guard;
globalThis.valkyr = rp;

alt.on('resourceStop', () => rp.stop());
rp.start();
alt.log('[valkyr] started, enforce=' + rp.cfg.valkyr.enforce + ', localEnforce=' + rp.cfg.localEnforce);
