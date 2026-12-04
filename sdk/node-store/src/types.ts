export type PlayerId = string | bigint | number

export interface BanInput { player: PlayerId; reason?: string; source?: string; minutes?: number }
export interface BanRecord { player: string; reason: string; source: string; createdAt: Date; expiresAt: Date | null }
export interface TrustInput { trust?: number; probability?: number; action?: string }
export interface TrustRecord { player: string; trust: number; probability: number; lastAction: string; updatedAt: Date }
/** payload is the JSON text of the events, kept as text so 64 bit ids stay exact. */
export interface QueuedBatch { id: number; matchId: string; payload: string; createdAt: Date }

/** What every store offers, with or without a database. */
export interface Store {
  /** 'kastor' when a database is in use, 'memory' for the fallback. */
  readonly kind: 'kastor' | 'memory'
  /** True when data survives a restart. */
  readonly persistent: boolean
  /** Database dialect name, or 'none'. */
  readonly dialect: string
  addBan(input: BanInput): Promise<BanRecord>
  removeBan(player: PlayerId): Promise<number>
  /** Synchronous, from the in-memory mirror (use it in connect handlers that cannot wait). */
  peekBan(player: PlayerId): BanRecord | null
  activeBan(player: PlayerId): Promise<BanRecord | null>
  listBans(): Promise<BanRecord[]>
  saveTrust(player: PlayerId, input: TrustInput): Promise<void>
  getTrust(player: PlayerId): Promise<TrustRecord | null>
  /** events: the JSON text from the SDK's toJson (exact 64 bit ids), or an array without big ids. */
  queuePush(matchId: string, events: unknown[] | string): Promise<void>
  queueTake(limit: number): Promise<QueuedBatch[]>
  queueDone(ids: number[]): Promise<void>
  queueSize(): Promise<number>
  prune(): Promise<{ queue: number; bans: number }>
  close(): Promise<void>
}

export interface StoreOptions {
  /** A Kastor adapter you built yourself (kastor-orm/mysql, /sqlite, /postgres ...). */
  adapter?: unknown
  /** Or a connection string: mysql://, mariadb://, postgres://, sqlite:path or an oxmysql style string. */
  url?: string
  /** Apply the packaged SQL migrations at start. Default true. */
  migrate?: boolean
  migrationsDir?: string
  /** Hard cap of queued batches, oldest dropped first. Default 2000. */
  maxQueueRows?: number
  /** Queued batches older than this are discarded instead of replayed. Default 10 minutes. */
  queueTtlMs?: number
  log?: (message: string) => void
}
