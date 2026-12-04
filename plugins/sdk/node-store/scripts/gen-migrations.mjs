// Writes readable SQL migrations for every supported dialect from src/schema.ts, using Kastor's own diff and
// renderer. Run again after editing the schema: it adds a new migration folder only when the schema changed.
// Dialects other than sqlite are rendered without a live server (statements only), so they are reviewed by hand.
import { readFileSync, mkdirSync, existsSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { toSchemaIR } from 'kastor-orm';
import { diffSchemas, planStatements, renderMigration, nextId, writeMigration, writeLock, readMigrations } from 'kastor-orm/migrate';
import { sqliteDialect } from 'kastor-orm/sqlite';
import { mysqlDialect } from 'kastor-orm/mysql';
import { mariadbDialect } from 'kastor-orm/mariadb';
import { postgresDialect } from 'kastor-orm/postgres';
import { schema } from '../src/schema.ts';

const here = dirname(fileURLToPath(import.meta.url));
const version = JSON.parse(readFileSync(join(here, '..', 'node_modules', 'kastor-orm', 'package.json'), 'utf8')).version;
const dialects = { sqlite: sqliteDialect, mysql: mysqlDialect, mariadb: mariadbDialect, postgres: postgresDialect };

const target = toSchemaIR(schema);
const empty = toSchemaIR({});
for (const [name, dialect] of Object.entries(dialects)) {
  const dir = join(here, '..', 'migrations', name);
  mkdirSync(dir, { recursive: true });
  if (readMigrations(dir).length > 0) { console.log(name + ': already has migrations, skipped'); continue; }
  const diff = diffSchemas(empty, target, { dialect });
  const planned = planStatements(dialect, empty, diff.ops);
  const steps = planned.map((p) => ({ op: p.op, statements: p.statements }));
  const sql = renderMigration({ id: nextId(dir, 'init'), dialect: dialect.name, version, steps, warnings: diff.warnings });
  writeMigration(dir, nextId(dir, 'init'), sql);
  writeLock(dir, dialect.name);
  console.log(name + ': wrote ' + steps.length + ' steps');
}
