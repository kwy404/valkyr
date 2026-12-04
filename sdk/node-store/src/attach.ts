import type { Store } from './types'

/** The pieces of the Valkyr Node SDK that the store needs. Pass `require('valkyr')`. */
export interface SdkLike { toJson(value: unknown): string }

interface ClientLike {
  o: {
    matchId: string
    onDrop?: (events: object[], reason: string) => void
    onVerdict?: (v: { player: string; action: string; probability?: number; trust?: number }, ctx: { enforce: boolean; allowBan: boolean; restrictMinutes: number }) => void
  }
  requeue(events: string | object[]): number
  flush(): Promise<void>
}

export interface AttachOptions {
  /** Batches replayed per round. Default 10. */
  replayBatch?: number
  /** Replay interval. Default 15 s. 0 disables the timer (call replay() yourself). */
  replayEveryMs?: number
  log?: (m: string) => void
}

export interface Attached {
  replay(): Promise<number>
  stop(): void
}

/**
 * Wires a ValkyrClient to a store:
 * - batches that could not be delivered (Valkyr down, queue full) are stored and replayed later;
 * - every verdict updates the trust cache;
 * - an enforced `restrict`, or an enforced `ban` with allow_ban on, is written to the ban cache.
 */
export function attachToClient(client: ClientLike, store: Store, sdk: SdkLike, options: AttachOptions = {}): Attached {
  const log = options.log ?? (() => {})
  const prevDrop = client.o.onDrop
  client.o.onDrop = (events, reason) => {
    if (reason === 'unreachable' || reason === 'overflow') store.queuePush(client.o.matchId, sdk.toJson(events)).catch((e) => log('valkyr-store: queue write failed: ' + e))
    if (prevDrop) prevDrop(events, reason)
  }
  const prevVerdict = client.o.onVerdict
  client.o.onVerdict = (v, ctx) => {
    store.saveTrust(v.player, { trust: v.trust, probability: v.probability, action: v.action }).catch((e) => log('valkyr-store: trust write failed: ' + e))
    if (ctx.enforce && v.action === 'restrict') void store.addBan({ player: v.player, reason: 'valkyr restrict', minutes: ctx.restrictMinutes })
    if (ctx.enforce && v.action === 'ban' && ctx.allowBan) void store.addBan({ player: v.player, reason: 'valkyr ban' })
    if (prevVerdict) prevVerdict(v, ctx)
  }
  let busy = false
  const replay = async (): Promise<number> => {
    if (busy) return 0
    busy = true
    try {
      const batches = await store.queueTake(options.replayBatch ?? 10)
      let n = 0
      for (const b of batches) {
        try { n += client.requeue(b.payload) } catch (e) { log('valkyr-store: dropped an unreadable queued batch: ' + e) }
      }
      // Safe to delete now: if delivery fails again the client's onDrop stores the batch again.
      await store.queueDone(batches.map((b) => b.id))
      if (n > 0) await client.flush()
      return n
    } finally { busy = false }
  }
  let timer: ReturnType<typeof setInterval> | null = null
  const every = options.replayEveryMs ?? 15000
  if (every > 0) {
    timer = setInterval(() => { replay().catch((e) => log('valkyr-store: replay failed: ' + e)) }, every)
    if (timer.unref) timer.unref()
  }
  replay().catch(() => {})
  return { replay, stop: () => { if (timer) clearInterval(timer) } }
}
