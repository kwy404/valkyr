"use strict";
Object.defineProperty(exports, "__esModule", { value: true });
exports.MemoryStore = exports.pid = void 0;
const pid = (p) => String(p);
exports.pid = pid;
/** The no-database fallback. Same behaviour, lost on restart. Also used as the mirror of the database store. */
class MemoryStore {
    maxQueueRows;
    queueTtlMs;
    now;
    kind = 'memory';
    persistent = false;
    dialect = 'none';
    bans = new Map();
    trust = new Map();
    queue = [];
    nextId = 1;
    constructor(maxQueueRows = 2000, queueTtlMs = 10 * 60 * 1000, now = Date.now) {
        this.maxQueueRows = maxQueueRows;
        this.queueTtlMs = queueTtlMs;
        this.now = now;
    }
    activeOf(r) {
        if (!r)
            return null;
        if (r.expiresAt && r.expiresAt.getTime() <= this.now())
            return null;
        return r;
    }
    async addBan(b) {
        const createdAt = new Date(this.now());
        const rec = { player: (0, exports.pid)(b.player), reason: b.reason ?? '', source: b.source ?? 'valkyr', createdAt, expiresAt: b.minutes && b.minutes > 0 ? new Date(createdAt.getTime() + b.minutes * 60000) : null };
        this.bans.set(rec.player, rec);
        return rec;
    }
    async removeBan(player) { return this.bans.delete((0, exports.pid)(player)) ? 1 : 0; }
    peekBan(player) { return this.activeOf(this.bans.get((0, exports.pid)(player))); }
    async activeBan(player) { return this.peekBan(player); }
    async listBans() { return [...this.bans.values()].filter((r) => this.activeOf(r)); }
    async saveTrust(player, i) {
        const old = this.trust.get((0, exports.pid)(player));
        this.trust.set((0, exports.pid)(player), { player: (0, exports.pid)(player), trust: i.trust ?? old?.trust ?? 100, probability: i.probability ?? old?.probability ?? 0, lastAction: i.action ?? old?.lastAction ?? 'none', updatedAt: new Date(this.now()) });
    }
    async getTrust(player) { return this.trust.get((0, exports.pid)(player)) ?? null; }
    async queuePush(matchId, events) {
        const payload = typeof events === 'string' ? events : JSON.stringify(events);
        this.queue.push({ id: this.nextId++, matchId, payload, createdAt: new Date(this.now()) });
        while (this.queue.length > this.maxQueueRows)
            this.queue.shift();
    }
    async queueTake(limit) {
        const cutoff = this.now() - this.queueTtlMs;
        return this.queue.filter((q) => q.createdAt.getTime() >= cutoff).slice(0, limit);
    }
    async queueDone(ids) { const s = new Set(ids); this.queue = this.queue.filter((q) => !s.has(q.id)); }
    async queueSize() { return this.queue.length; }
    async prune() {
        const cutoff = this.now() - this.queueTtlMs;
        const q = this.queue.length;
        this.queue = this.queue.filter((x) => x.createdAt.getTime() >= cutoff);
        let b = 0;
        for (const [k, r] of this.bans)
            if (!this.activeOf(r)) {
                this.bans.delete(k);
                b++;
            }
        return { queue: q - this.queue.length, bans: b };
    }
    async close() { }
}
exports.MemoryStore = MemoryStore;
