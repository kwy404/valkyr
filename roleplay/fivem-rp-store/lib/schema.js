"use strict";
Object.defineProperty(exports, "__esModule", { value: true });
exports.schema = exports.queue = exports.trust = exports.bans = void 0;
// The whole database layout, as plain TypeScript. Kastor infers the row types from it.
// Player ids are unsigned 64 bit numbers, so they are stored as decimal strings (no precision loss
// in any database or driver).
const kastor_orm_1 = require("kastor-orm");
/** Local ban cache: bans issued by verdicts or by an admin, checked when a player connects. */
exports.bans = (0, kastor_orm_1.table)('valkyr_bans', {
    id: kastor_orm_1.t.id(),
    player: kastor_orm_1.t.string(24),
    reason: kastor_orm_1.t.string(255).default(''),
    source: kastor_orm_1.t.string(32).default('valkyr'),
    createdAt: kastor_orm_1.t.datetime().defaultNow(),
    expiresAt: kastor_orm_1.t.datetime().nullable(),
    lifted: kastor_orm_1.t.boolean().default(false),
}, { indexes: (b) => [(0, kastor_orm_1.index)(b.player)] });
/** Last known standing per player, so a restart does not forget who was already suspicious. */
exports.trust = (0, kastor_orm_1.table)('valkyr_trust', {
    id: kastor_orm_1.t.id(),
    player: kastor_orm_1.t.string(24).unique(),
    trust: kastor_orm_1.t.float().default(100),
    probability: kastor_orm_1.t.float().default(0),
    lastAction: kastor_orm_1.t.string(16).default('none'),
    updatedAt: kastor_orm_1.t.datetime().defaultNow(),
});
/** Events that could not be delivered while Valkyr was unreachable. Replayed in order, then deleted. */
exports.queue = (0, kastor_orm_1.table)('valkyr_queue', {
    id: kastor_orm_1.t.id(),
    matchId: kastor_orm_1.t.string(64),
    payload: kastor_orm_1.t.text(),
    createdAt: kastor_orm_1.t.datetime().defaultNow(),
}, { indexes: (q) => [(0, kastor_orm_1.index)(q.createdAt)] });
exports.schema = { bans: exports.bans, trust: exports.trust, queue: exports.queue };
