export type Id = bigint | string | number;
export interface Vec3 { x: number; y: number; z: number }
export interface Verdict { player: string; action: string; reason?: string; probability?: number; trust?: number }
export interface Options {
  baseUrl?: string; apiKey?: string; signingSecret?: string; matchId?: string;
  batchSize?: number; flushIntervalMs?: number; frameHz?: number; maxEventsPerSecond?: number;
  maxQueue?: number; maxAttempts?: number; retryBaseMs?: number; timeoutMs?: number; pollIntervalMs?: number;
  minAction?: string; enforce?: boolean; allowBan?: boolean; restrictMinutes?: number; pingWarnMs?: number;
  onVerdict?: (v: Verdict, ctx: { enforce: boolean; allowBan: boolean; restrictMinutes: number }) => void;
  onError?: (e: Error) => void;
  /** Called with events that could not be delivered. Use it to keep them in a store (see sdk/node-store). */
  onDrop?: (events: object[], reason: 'unreachable' | 'overflow' | 'rejected') => void;
  transport?: (method: string, url: string, headers: Record<string, string>, body: string | null) => Promise<{ status: number; body: string }>;
  now?: () => number;
}
export class ValkyrClient {
  constructor(options?: Options);
  start(): void; stop(): Promise<void>; flush(): Promise<void>; poll(): Promise<void>; endMatch(): Promise<void>;
  spawn(player: Id, pos: Vec3, team?: number): void;
  frame(player: Id, pos: Vec3, yaw: number, pitch: number, onGround?: boolean, jump?: boolean, clientTimeMs?: number): boolean;
  shot(player: Id, o: { weapon?: number; yaw?: number; pitch?: number; target?: Id | null; bone?: 'head' | 'body' | 'limb'; latencyMs?: number; clientTimeMs?: number }): void;
  ability(player: Id, ability: number): void;
  economy(player: Id, resource: string, delta: number, balance: number, reason?: string): void;
  kill(killer: Id): void; death(victim: Id): void; chat(player: Id, length: number): void;
  item(item: Id, action: 'create' | 'transfer' | 'destroy', from?: Id | null, to?: Id | null): void;
  sound(player: Id, pos: Vec3, radius: number): void;
  profile(player: Id, o: { rating?: number; mouse_step_deg?: number; matches_played?: number }): void;
  ping(player: Id, pingMs: number, lossPct: number): void;
  /** Puts stored events (JSON text or parsed) back on the queue. Returns how many. */
  requeue(events: string | object[]): number;
  readonly dropped: number; readonly sent: number;
}
export function fnv1a64(text: string): bigint;
export function signHeader(secret: string, tMs: number, body: string | Buffer): string;
export function verifySignature(secret: string, header: string, body: string | Buffer, nowMs?: number, toleranceMs?: number): boolean;
export function toJson(v: unknown): string;
export function parseJson(t: string): any;
