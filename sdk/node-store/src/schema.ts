// The whole database layout, as plain TypeScript. Kastor infers the row types from it.
// Player ids are unsigned 64 bit numbers, so they are stored as decimal strings (no precision loss
// in any database or driver).
import { table, t, index, uniqueIndex } from 'kastor-orm'

/** Local ban cache: bans issued by verdicts or by an admin, checked when a player connects. */
export const bans = table('valkyr_bans', {
  id: t.id(),
  player: t.string(24),
  reason: t.string(255).default(''),
  source: t.string(32).default('valkyr'),
  createdAt: t.datetime().defaultNow(),
  expiresAt: t.datetime().nullable(),
  lifted: t.boolean().default(false),
}, { indexes: (b) => [index(b.player)] })

/** Last known standing per player, so a restart does not forget who was already suspicious. */
export const trust = table('valkyr_trust', {
  id: t.id(),
  player: t.string(24).unique(),
  trust: t.float().default(100),
  probability: t.float().default(0),
  lastAction: t.string(16).default('none'),
  updatedAt: t.datetime().defaultNow(),
})

/** Events that could not be delivered while Valkyr was unreachable. Replayed in order, then deleted. */
export const queue = table('valkyr_queue', {
  id: t.id(),
  matchId: t.string(64),
  payload: t.text(),
  createdAt: t.datetime().defaultNow(),
}, { indexes: (q) => [index(q.createdAt)] })

export const schema = { bans, trust, queue }
export type Schema = typeof schema
