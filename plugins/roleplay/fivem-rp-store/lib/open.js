"use strict";
Object.defineProperty(exports, "__esModule", { value: true });
exports.parseConnectionString = parseConnectionString;
exports.adapterFromUrl = adapterFromUrl;
exports.createStore = createStore;
const node_fs_1 = require("node:fs");
const node_path_1 = require("node:path");
const kastor_store_1 = require("./kastor-store");
const memory_1 = require("./memory");
const noop = () => { };
/** Turns an oxmysql style connection string into a mysql:// URL. oxmysql accepts both forms:
 *  `mysql://user:pass@host:3306/db?charset=utf8mb4` and `user=root;password=x;host=127.0.0.1;port=3306;database=db`. */
function parseConnectionString(input) {
    const s = input.trim();
    if (/^[a-z][a-z0-9+.-]*:/i.test(s) && !s.includes(';'))
        return s;
    const kv = {};
    for (const part of s.split(';')) {
        const i = part.indexOf('=');
        if (i > 0)
            kv[part.slice(0, i).trim().toLowerCase()] = part.slice(i + 1).trim();
    }
    const user = encodeURIComponent(kv.user ?? kv.uid ?? kv.username ?? 'root');
    const pass = kv.password ?? kv.pwd ?? '';
    const host = kv.host ?? kv.server ?? kv.ip ?? '127.0.0.1';
    const port = kv.port ?? '3306';
    const db = kv.database ?? kv.db ?? kv.initial_catalog ?? '';
    return 'mysql://' + user + (pass ? ':' + encodeURIComponent(pass) : '') + '@' + host + ':' + port + '/' + db;
}
// eslint-disable-next-line @typescript-eslint/no-explicit-any
function tryRequire(name) {
    try {
        return require(name);
    }
    catch {
        return null;
    }
}
/** Builds a Kastor adapter from a URL when the matching driver is installed, else returns null and says why. */
function adapterFromUrl(url, log) {
    const u = parseConnectionString(url);
    const kastor = (sub) => tryRequire('kastor-orm/' + sub);
    if (/^(sqlite|file):/i.test(u)) {
        const path = u.replace(/^(sqlite|file):(\/\/)?/i, '') || ':memory:';
        const sqliteAdapter = kastor('sqlite');
        if (!sqliteAdapter) {
            log('valkyr-store: kastor-orm/sqlite not available');
            return null;
        }
        const nodeSqlite = tryRequire('node:sqlite');
        if (nodeSqlite && nodeSqlite.DatabaseSync)
            return sqliteAdapter.sqlite(new nodeSqlite.DatabaseSync(path));
        const Better = tryRequire('better-sqlite3');
        if (Better)
            return sqliteAdapter.sqlite(new Better(path));
        log('valkyr-store: no SQLite driver (node:sqlite needs Node 22.5 or later, or install better-sqlite3)');
        return null;
    }
    if (/^(mysql|mariadb):/i.test(u)) {
        const isMaria = /^mariadb:/i.test(u);
        const driver = isMaria ? tryRequire('mariadb') : tryRequire('mysql2/promise');
        const mod = kastor(isMaria ? 'mariadb' : 'mysql');
        if (!driver || !mod) {
            log('valkyr-store: install ' + (isMaria ? 'mariadb' : 'mysql2') + ' next to kastor-orm to use ' + (isMaria ? 'MariaDB' : 'MySQL'));
            return null;
        }
        return isMaria ? mod.mariadb(driver.createPool(u)) : mod.mysql(driver.createPool(u));
    }
    if (/^postgres(ql)?:/i.test(u)) {
        const pg = tryRequire('pg');
        const mod = kastor('postgres');
        if (!pg || !mod) {
            log('valkyr-store: install pg next to kastor-orm to use PostgreSQL');
            return null;
        }
        return mod.postgres(new pg.Pool({ connectionString: u }));
    }
    log('valkyr-store: unsupported connection string, expected mysql://, mariadb://, postgres:// or sqlite:');
    return null;
}
/**
 * Opens the store. Never throws: when kastor-orm, the driver or the database is missing or broken, it logs the
 * reason and returns the in-memory store, so the game integration keeps running.
 */
async function createStore(options = {}) {
    const log = options.log ?? noop;
    const maxQueueRows = options.maxQueueRows ?? 2000;
    const ttl = options.queueTtlMs ?? 10 * 60 * 1000;
    const fallback = (why) => { log('valkyr-store: ' + why + '. Using the in-memory store (nothing is kept across restarts).'); return new memory_1.MemoryStore(maxQueueRows, ttl); };
    if (!options.adapter && !options.url)
        return fallback('no database configured');
    const core = tryRequire('kastor-orm');
    if (!core)
        return fallback('kastor-orm is not installed');
    let adapter = options.adapter ?? null;
    try {
        if (!adapter)
            adapter = adapterFromUrl(options.url, log);
        if (!adapter)
            return fallback('no usable adapter');
        const { schema } = require('./schema');
        const db = core.kastor({ adapter, schema });
        const dialect = adapter.dialect?.name ?? 'unknown';
        if (options.migrate !== false) {
            const dir = options.migrationsDir ?? migrationsFor(dialect);
            if (!dir) {
                await db.$disconnect();
                return fallback('no packaged migrations for ' + dialect);
            }
            const migrate = tryRequire('kastor-orm/migrate');
            if (!migrate) {
                await db.$disconnect();
                return fallback('kastor-orm/migrate is not available');
            }
            await migrate.deploy(adapter, dir);
        }
        const store = new kastor_store_1.KastorStore(db, dialect, log, maxQueueRows, ttl);
        await store.load();
        log('valkyr-store: using ' + dialect + ' through kastor-orm');
        return store;
    }
    catch (e) {
        return fallback('could not open the database (' + (e instanceof Error ? e.message : String(e)) + ')');
    }
}
function migrationsFor(dialect) {
    const name = dialect === 'postgres' || dialect === 'mysql' || dialect === 'mariadb' || dialect === 'sqlite' ? dialect : null;
    if (!name)
        return null;
    const dir = (0, node_path_1.join)(__dirname, '..', 'migrations', name);
    return (0, node_fs_1.existsSync)(dir) ? dir : null;
}
