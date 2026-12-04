"use strict";
Object.defineProperty(exports, "__esModule", { value: true });
exports.KastorStore = void 0;
const memory_1 = require("./memory");
/**
 * Database backed store. Reads of bans come from an in-memory mirror that is loaded at start, so connect
 * handlers never wait on the database. If the database fails later, the store logs once, keeps working from
 * memory and retries the database on the next call.
 */
class KastorStore extends memory_1.MemoryStore {
    db;
    log;
    kind = 'kastor';
    persistent = true;
    dialect;
    healthy = true;
    constructor(db, dialect, log, maxQueueRows, queueTtlMs, now = Date.now) {
        super(maxQueueRows, queueTtlMs, now);
        this.db = db;
        this.log = log;
        this.dialect = dialect;
    }
    fail(what, e) {
        if (this.healthy)
            this.log('valkyr-store: database ' + what + ' failed, continuing from memory: ' + (e instanceof Error ? e.message : String(e)));
        this.healthy = false;
    }
    ok() {
        if (!this.healthy)
            this.log('valkyr-store: database is back');
        this.healthy = true;
    }
    /** Loads active bans into the mirror. Called once after migrations. */
    async load() {
        const rows = await this.db.bans.findMany({ where: { lifted: false } });
        for (const r of rows) {
            const rec = { player: r.player, reason: r.reason, source: r.source, createdAt: r.createdAt, expiresAt: r.expiresAt };
            if (this.activeOf(rec))
                this.bans.set(rec.player, rec);
        }
    }
    async addBan(b) {
        const rec = await super.addBan(b);
        try {
            await this.db.bans.create({ data: { player: rec.player, reason: rec.reason.slice(0, 255), source: rec.source.slice(0, 32), createdAt: rec.createdAt, expiresAt: rec.expiresAt } });
            this.ok();
        }
        catch (e) {
            this.fail('ban write', e);
        }
        return rec;
    }
    async removeBan(player) {
        const n = await super.removeBan(player);
        try {
            await this.db.bans.updateMany({ where: { player: (0, memory_1.pid)(player), lifted: false }, data: { lifted: true } });
            this.ok();
        }
        catch (e) {
            this.fail('ban update', e);
        }
        return n;
    }
    async listBans() { return super.listBans(); }
    async saveTrust(player, i) {
        await super.saveTrust(player, i);
        const cur = this.trust.get((0, memory_1.pid)(player));
        try {
            await this.db.trust.upsert({
                where: { player: cur.player },
                create: { player: cur.player, trust: cur.trust, probability: cur.probability, lastAction: cur.lastAction.slice(0, 16), updatedAt: cur.updatedAt },
                update: { trust: cur.trust, probability: cur.probability, lastAction: cur.lastAction.slice(0, 16), updatedAt: cur.updatedAt },
            });
            this.ok();
        }
        catch (e) {
            this.fail('trust write', e);
        }
    }
    async getTrust(player) {
        const hit = this.trust.get((0, memory_1.pid)(player));
        if (hit)
            return hit;
        try {
            const r = await this.db.trust.findFirst({ where: { player: (0, memory_1.pid)(player) } });
            this.ok();
            if (!r)
                return null;
            const rec = { player: r.player, trust: r.trust, probability: r.probability, lastAction: r.lastAction, updatedAt: r.updatedAt };
            this.trust.set(rec.player, rec);
            return rec;
        }
        catch (e) {
            this.fail('trust read', e);
            return null;
        }
    }
    async queuePush(matchId, events) {
        const payload = typeof events === 'string' ? events : JSON.stringify(events);
        try {
            await this.db.queue.create({ data: { matchId: matchId.slice(0, 64), payload } });
            this.ok();
            const over = (await this.db.queue.count({})) - this.maxQueueRows;
            if (over > 0) {
                const old = await this.db.queue.findMany({ orderBy: { id: 'asc' }, take: over, select: { id: true } });
                await this.db.queue.deleteMany({ where: { id: { in: old.map((o) => o.id) } } });
            }
        }
        catch (e) {
            this.fail('queue write', e);
            await super.queuePush(matchId, payload);
        }
    }
    async queueTake(limit) {
        const out = await super.queueTake(limit);
        try {
            const rows = await this.db.queue.findMany({ where: { createdAt: { gte: new Date(this.now() - this.queueTtlMs) } }, orderBy: { id: 'asc' }, take: limit });
            this.ok();
            for (const r of rows)
                out.push({ id: r.id, matchId: r.matchId, payload: r.payload, createdAt: r.createdAt });
        }
        catch (e) {
            this.fail('queue read', e);
        }
        return out.slice(0, limit);
    }
    async queueDone(ids) {
        await super.queueDone(ids);
        if (ids.length === 0)
            return;
        try {
            await this.db.queue.deleteMany({ where: { id: { in: ids } } });
            this.ok();
        }
        catch (e) {
            this.fail('queue delete', e);
        }
    }
    async queueSize() {
        let n = this.queue.length;
        try {
            n += await this.db.queue.count({});
            this.ok();
        }
        catch (e) {
            this.fail('queue count', e);
        }
        return n;
    }
    async prune() {
        const mem = await super.prune();
        try {
            const q = await this.db.queue.deleteMany({ where: { createdAt: { lt: new Date(this.now() - this.queueTtlMs) } } });
            const b = await this.db.bans.deleteMany({ where: { OR: [{ lifted: true }, { expiresAt: { lt: new Date(this.now()) } }] } });
            this.ok();
            return { queue: mem.queue + (q.count ?? 0), bans: mem.bans + (b.count ?? 0) };
        }
        catch (e) {
            this.fail('prune', e);
            return mem;
        }
    }
    async close() {
        try {
            await this.db.$disconnect();
        }
        catch { /* already closed */ }
    }
}
exports.KastorStore = KastorStore;
