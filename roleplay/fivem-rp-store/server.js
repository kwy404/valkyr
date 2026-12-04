'use strict'
// valkyr-store: optional persistence for valkyr_rp, built on the Kastor ORM (kastor-orm).
// It reads the same convar oxmysql uses, so ESX, QBCore and vRP servers need no extra setup.
// Without a database, or without `npm install` in this folder, it falls back to memory and says so.

const { createStore, parseConnectionString } = require('./lib/index.js')

// Dates do not cross the Lua boundary well, so bans leave as plain tables (expires is epoch seconds, 0 = permanent).
const plainBan = (b) => (b ? { player: b.player, reason: b.reason, source: b.source, expires: b.expiresAt ? Math.floor(b.expiresAt.getTime() / 1000) : 0 } : null)

const log = (m) => console.log('[valkyr-store] ' + m)
let store = null
let ready = false

function connectionString() {
  const own = GetConvar('valkyr_store_url', '')
  if (own !== '') return own
  return GetConvar('mysql_connection_string', '')
}

async function boot() {
  const url = connectionString()
  store = await createStore({ url: url === '' ? undefined : parseConnectionString(url), log })
  ready = true
  log('ready, storage: ' + store.kind + (store.persistent ? ' (' + store.dialect + ')' : ' (not persistent)'))
  emit('valkyr-store:ready', store.kind)
}

const booted = boot().catch((e) => { log('start failed, nothing is stored: ' + (e && e.message)) })

// Exports are safe to call at any time. Before the store is ready they return null or do nothing.
const guard = (fn, fallback) => async (...a) => {
  await booted
  if (!store) return fallback
  try { return await fn(...a) } catch (e) { log('call failed: ' + (e && e.message)); return fallback }
}

exports('Kind', () => (ready ? store.kind : 'none'))
exports('AddBan', guard(async (player, reason, minutes, source) => { await store.addBan({ player, reason, minutes, source: source || 'valkyr' }) }, null))
exports('RemoveBan', guard((player) => store.removeBan(player), 0))
exports('ActiveBan', guard(async (player) => plainBan(await store.activeBan(player)), null))
// Synchronous, for playerConnecting handlers that cannot wait.
exports('PeekBan', (player) => (ready && store ? plainBan(store.peekBan(player)) : null))
exports('SaveTrust', guard((player, trust, probability, action) => store.saveTrust(player, { trust, probability, action }), null))
exports('GetTrust', guard(async (player) => { const t = await store.getTrust(player); return t ? { trust: t.trust, probability: t.probability, action: t.lastAction } : null }, null))
exports('QueuePush', guard((matchId, eventsJson) => store.queuePush(matchId, eventsJson), null))
exports('QueueTake', guard((limit) => store.queueTake(limit || 50), []))
exports('QueueDone', guard((ids) => store.queueDone(ids), null))

on('onResourceStop', (name) => { if (name === GetCurrentResourceName() && store) store.close() })
