import type { BanInput, BanRecord, PlayerId, QueuedBatch, Store, TrustInput, TrustRecord } from './types'

export const pid = (p: PlayerId): string => String(p)

/** The no-database fallback. Same behaviour, lost on restart. Also used as the mirror of the database store. */
export class MemoryStore implements Store {
  readonly kind: 'kastor' | 'memory' = 'memory'
  readonly persistent: boolean = false
  readonly dialect: string = 'none'
  bans = new Map<string, BanRecord>()
  trust = new Map<string, TrustRecord>()
  queue: QueuedBatch[] = []
  nextId = 1
  constructor(protected maxQueueRows = 2000, protected queueTtlMs = 10 * 60 * 1000, protected now: () => number = Date.now) {}

  protected activeOf(r: BanRecord | undefined): BanRecord | null {
    if (!r) return null
    if (r.expiresAt && r.expiresAt.getTime() <= this.now()) return null
    return r
  }

  async addBan(b: BanInput): Promise<BanRecord> {
    const createdAt = new Date(this.now())
    const rec: BanRecord = { player: pid(b.player), reason: b.reason ?? '', source: b.source ?? 'valkyr', createdAt, expiresAt: b.minutes && b.minutes > 0 ? new Date(createdAt.getTime() + b.minutes * 60000) : null }
    this.bans.set(rec.player, rec)
    return rec
  }
  async removeBan(player: PlayerId): Promise<number> { return this.bans.delete(pid(player)) ? 1 : 0 }
  peekBan(player: PlayerId): BanRecord | null { return this.activeOf(this.bans.get(pid(player))) }
  async activeBan(player: PlayerId): Promise<BanRecord | null> { return this.peekBan(player) }
  async listBans(): Promise<BanRecord[]> { return [...this.bans.values()].filter((r) => this.activeOf(r)) }

  async saveTrust(player: PlayerId, i: TrustInput): Promise<void> {
    const old = this.trust.get(pid(player))
    this.trust.set(pid(player), { player: pid(player), trust: i.trust ?? old?.trust ?? 100, probability: i.probability ?? old?.probability ?? 0, lastAction: i.action ?? old?.lastAction ?? 'none', updatedAt: new Date(this.now()) })
  }
  async getTrust(player: PlayerId): Promise<TrustRecord | null> { return this.trust.get(pid(player)) ?? null }

  async queuePush(matchId: string, events: unknown[] | string): Promise<void> {
    const payload = typeof events === 'string' ? events : JSON.stringify(events)
    this.queue.push({ id: this.nextId++, matchId, payload, createdAt: new Date(this.now()) })
    while (this.queue.length > this.maxQueueRows) this.queue.shift()
  }
  async queueTake(limit: number): Promise<QueuedBatch[]> {
    const cutoff = this.now() - this.queueTtlMs
    return this.queue.filter((q) => q.createdAt.getTime() >= cutoff).slice(0, limit)
  }
  async queueDone(ids: number[]): Promise<void> { const s = new Set(ids); this.queue = this.queue.filter((q) => !s.has(q.id)) }
  async queueSize(): Promise<number> { return this.queue.length }
  async prune(): Promise<{ queue: number; bans: number }> {
    const cutoff = this.now() - this.queueTtlMs
    const q = this.queue.length
    this.queue = this.queue.filter((x) => x.createdAt.getTime() >= cutoff)
    let b = 0
    for (const [k, r] of this.bans) if (!this.activeOf(r)) { this.bans.delete(k); b++ }
    return { queue: q - this.queue.length, bans: b }
  }
  async close(): Promise<void> {}
}
