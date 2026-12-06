import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { pathToFileURL } from 'node:url'

const [pgliteEntry] = process.argv.slice(2)
assert.ok(pgliteEntry, 'Pass the absolute path to the isolated PGlite package dist/index.js')
const { PGlite } = await import(pathToFileURL(pgliteEntry))
const read = (path) => readFile(new URL(`../../services/core/platform/${path}`, import.meta.url), 'utf8')

const migrationSource = await read('src/migrations.rs')
const systemSteps = migrationSource.split('pub const SYSTEM_MIGRATIONS')[1].split('pub fn migrate')[0]
const legacy = [...systemSteps.matchAll(/\(\s*([12]),\s*"([^"]+)",?\s*\),/g)]
assert.deepEqual(legacy.map((step) => step[1]), ['1', '2'])
assert.match(systemSteps, /\(3, include_str!\("durable_work\.sql"\)\)/)

const db = new PGlite()
try {
  await db.exec(`CREATE SCHEMA system; ${legacy.map((step) => step[2]).join('\n')}`)
  await db.exec(`
    INSERT INTO system.idempotency (user_id, key, command, status, body, created_at_ms, request_fingerprint)
    VALUES ('fixture-actor', 'old-studio', 'codes_retire', 200, 'null', 1, NULL),
           ('fixture-actor', 'cross-transport', 'add_inventory_item', 200, '"fixture-item"', 2,
            decode(repeat('03', 32), 'hex'));
  `)
  const claims = () => db.query(`
    SELECT user_id, key, command, status, body, created_at_ms, request_fingerprint
    FROM system.idempotency ORDER BY key
  `)
  const before = await claims()
  await db.exec(await read('src/durable_work.sql'))
  assert.deepEqual(await claims(), before)
  await db.exec(await read('tests/durable_work.sql'))
  assert.deepEqual(await claims(), before)
  const { rows } = await db.query('SHOW server_version')
  console.log(`PostgreSQL ${rows[0].server_version} (PGlite) | legacy claims, outbox, leases, backoff, inbox: PASS`)
} catch (error) {
  console.error(error.code ?? 'fixture failure', error.message, error.where ?? '')
  process.exitCode = 1
} finally {
  await db.close()
}
