// Copies the compiled store and the SQL migrations into the FiveM resource, which has no build step.
import { cpSync, rmSync, mkdirSync, readdirSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { join, dirname } from 'node:path'

const here = dirname(fileURLToPath(import.meta.url))
const pkg = join(here, '..')
const dest = join(pkg, '..', '..', 'roleplay', 'fivem-rp-store')
rmSync(join(dest, 'lib'), { recursive: true, force: true })
rmSync(join(dest, 'migrations'), { recursive: true, force: true })
mkdirSync(join(dest, 'lib'), { recursive: true })
for (const f of readdirSync(join(pkg, 'dist'))) if (f.endsWith('.js')) cpSync(join(pkg, 'dist', f), join(dest, 'lib', f))
cpSync(join(pkg, 'migrations'), join(dest, 'migrations'), { recursive: true })
console.log('vendored into ' + dest)
