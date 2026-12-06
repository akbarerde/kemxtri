import assert from 'node:assert/strict'
import { execFile, spawn } from 'node:child_process'
import { createHash, randomBytes, randomUUID } from 'node:crypto'
import { once } from 'node:events'
import { mkdtemp, mkdir, readFile, readdir, unlink, writeFile } from 'node:fs/promises'
import { createServer as createHttpServer } from 'node:http'
import { createServer } from 'node:net'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { DatabaseSync } from 'node:sqlite'
import { setTimeout as delay } from 'node:timers/promises'
import { promisify } from 'node:util'

const [pgBin, apiPath, workerPath, fallbackPath] = process.argv.slice(2)
assert.ok(pgBin && apiPath && workerPath, 'Pass the PostgreSQL bin directory, API and Worker executables')
const run = promisify(execFile)
const scratch = await mkdtemp(join(tmpdir(), 'kemxtri-f0108-runtime-'))
const cluster = join(scratch, 'pg')
const appData = join(scratch, 'core')
const mailDir = join(scratch, 'local-mail')
await mkdir(appData)
await mkdir(mailDir)
const password = randomBytes(24).toString('hex')
const callbackToken = randomBytes(24).toString('hex')
const email = 'owner-f01-08@example.invalid'
const business = randomBytes(12).toString('hex')
const lookupKey = randomBytes(24).toString('hex')
const providerCanary = 'f0108-provider-response-canary'
const providerIds = new Map()
const captureIds = new Map()
const paymentRequestId = `pr-${randomUUID()}`
const providerRequests = []
let providerFixed = false
const provider = createHttpServer((req, res) => {
  const original = [...providerIds].find(([, id]) => req.url === `/v3/payments/${id}`)
  const authorized = req.headers.authorization === `Basic ${Buffer.from(`${lookupKey}:`).toString('base64')}`
  providerRequests.push({ method: req.method, path: req.url, authorized, version: req.headers['api-version'] })
  if (!original || !authorized || req.method !== 'GET' || req.headers['api-version'] !== '2024-11-11') {
    res.writeHead(400).end()
    return
  }
  const [capture, id] = original
  const firstCall = providerRequests.filter((request) => request.path.endsWith(id)).length === 1
  if (capture === 'capture-a' && firstCall) {
    res.writeHead(503).end()
    return
  }
  if (capture === 'capture-crash' && firstCall) {
    // The fixture accepted the GET but holds the response until the Worker stops.
    return
  }
  const result = payment(capture).data
  if (capture === 'capture-b' && !providerFixed) result.captures[0].capture_amount++
  const wire = JSON.stringify({
    ...result, metadata: { private: providerCanary },
  })
  const exact = new Map([['capture-a', '9007199254740993.250'], ['capture-crash', '1e-1022']]).get(capture)
  res.writeHead(200, { 'content-type': 'application/json' }).end(exact
    ? wire.replace('"capture_amount":165000.25', `"capture_amount":${exact}`) : wire)
}).listen(0, '127.0.0.1')
await once(provider, 'listening')
const children = new Set()
let pgStarted = false

function bin(name) {
  return join(resolve(pgBin), process.platform === 'win32' ? `${name}.exe` : name)
}

async function port() {
  const server = createServer().listen(0, '127.0.0.1')
  await once(server, 'listening')
  const { port } = server.address()
  await new Promise((done) => server.close(done))
  return port
}

const pgPort = await port()
const httpPort = await port()
const origin = `http://127.0.0.1:${httpPort}`
const baseEnv = Object.fromEntries(
  Object.entries(process.env).filter(([key]) => ['systemroot', 'path', 'temp', 'tmp'].includes(key.toLowerCase())),
)
const appEnv = {
  ...baseEnv,
  DATABASE_URL: `postgresql://fixture:${password}@127.0.0.1:${pgPort}/postgres`,
  DATA_DIR: appData,
  HOST: '127.0.0.1', PORT: String(httpPort),
  ORGANIZER_ORIGIN: origin, MARKETPLACE_ORIGIN: `http://localhost:${httpPort}`,
  KEMXTRI_MANAGED_MIGRATIONS: 'true',
  HUB_LOCAL_MAIL_DIR: mailDir,
  XENDIT_BUSINESS_ID: business, XENDIT_CALLBACK_TOKEN: callbackToken,
  XENDIT_LOOKUP_API_KEY: lookupKey, XENDIT_LOOKUP_ORIGIN: `http://127.0.0.1:${provider.address().port}`,
}

async function sql(text, database = 'postgres') {
  const { stdout } = await run(bin('psql'), [
    '-h', '127.0.0.1', '-p', String(pgPort), '-U', 'fixture', '-d', database,
    '-XAtq', '-v', 'ON_ERROR_STOP=1', '-c', text,
  ], { env: { ...baseEnv, PGPASSWORD: password }, timeout: 12_000 })
  return stdout.trim()
}

async function blockCommit(label) {
  const holder = spawn(bin('psql'), [
    '-h', '127.0.0.1', '-p', String(pgPort), '-U', 'fixture', '-d', 'postgres', '-XAtq', '-v', 'ON_ERROR_STOP=1',
  ], { env: { ...baseEnv, PGPASSWORD: password }, stdio: ['pipe', 'ignore', 'inherit'], windowsHide: true })
  const exit = once(holder, 'exit')
  holder.stdin.write(`BEGIN; SELECT pg_advisory_xact_lock(hashtext('${label}'));\n`)
  try {
    await eventually(async () => await sql(`SELECT count(*) FROM pg_stat_activity WHERE state='idle in transaction'
      AND query LIKE '%${label}%'`) === '1', `Could not acquire fixture lock ${label}`)
  } catch (error) {
    holder.kill()
    await exit
    throw error
  }
  return async () => {
    holder.stdin.end('COMMIT;\n')
    assert.deepEqual(await exit, [0, null])
  }
}

async function acceptedComparators() {
  const hub = process.env.F01_08_HUB_TEST_BINARY
  if (!hub) return
  const dsn = (database) => `postgresql://fixture:${password}@127.0.0.1:${pgPort}/${database}`
  async function legacyCase(name, database) {
    const result = await run(resolve(hub), ['--ignored', '--exact', name], {
      env: { ...baseEnv, KEMXTRI_F01_03_DATABASE_URL: dsn(database) }, timeout: 45_000,
    })
    assert.match(result.stdout, /1 passed/)
    console.log(`PASS F01-03 ${name}`)
  }
  for (const database of ['f0103_pre', 'f0103_restore', 'f0103_empty', 'f0104_0108']) {
    await sql(`CREATE DATABASE ${database}`)
  }
  await legacyCase('prepare_legacy_copy', 'f0103_pre')
  const dump = join(scratch, 'f0103-fixture.dump')
  const connection = ['-h', '127.0.0.1', '-p', String(pgPort), '-U', 'fixture']
  const pgEnv = { ...baseEnv, PGPASSWORD: password }
  await run(bin('pg_dump'), [...connection, '-Fc', '-f', dump, 'f0103_pre'], { env: pgEnv, timeout: 25_000 })
  await run(bin('pg_restore'), [...connection, '--exit-on-error', '-d', 'f0103_restore', dump], { env: pgEnv, timeout: 25_000 })
  await legacyCase('upgrade_legacy_copy', 'f0103_restore')
  await legacyCase('empty_tenants_and_rollback', 'f0103_empty')
  const core = process.env.F01_08_CORE_TEST_BINARY
  if (core) {
    await sql('CREATE DATABASE f0103_wipe')
    const name = 'import::wipe::tests::f01_03_import_wipe_preserves_projections_and_audit'
    const result = await run(resolve(core), ['--ignored', '--exact', name], {
      env: { ...baseEnv, KEMXTRI_F01_03_DATABASE_URL: dsn('f0103_wipe') }, timeout: 45_000,
    })
    assert.match(result.stdout, /1 passed/)
    console.log('PASS F01-03 wipe preserves projections, audit and migration history')
  }
  const { stdout } = await run(process.execPath, [
    'tests/contract/run-f01-04.mjs', resolve(apiPath), '--worker', resolve(workerPath),
    'tests/contract/f01-04-rpc-baseline.mjs', 'tests/contract/f01-04-quote.mjs',
    'tests/contract/f01-04-inventory.mjs',
  ], { env: { ...baseEnv, F01_04_DATABASE_URL: dsn('f0104_0108') }, timeout: 120_000 })
  assert.match(stdout, /pass\s+5/)
  console.log('PASS F01-04 native RPC, quote, inventory and Worker SSE, 5/5')
}

async function eventually(predicate, label) {
  for (let attempt = 0; attempt < 75; attempt++) {
    if (await predicate()) return
    await delay(100)
  }
  assert.fail(label)
}

function start(path, label, env = appEnv) {
  const process = spawn(resolve(path), [], { env, windowsHide: true })
  const output = []
  for (const stream of [process.stdout, process.stderr]) {
    stream.on('data', (chunk) => output.push(String(chunk)))
  }
  const child = { process, label, output, stopped: once(process, 'exit') }
  children.add(child)
  return child
}

async function stop(child) {
  if (child.process.exitCode === null) child.process.kill()
  await child.stopped
  children.delete(child)
}

async function healthy(child) {
  await eventually(async () => {
    assert.equal(child.process.exitCode, null, `${child.label} exited before health`)
    const response = await fetch(`${origin}/api/health`, { signal: AbortSignal.timeout(600) }).catch(() => null)
    return response?.ok
  }, `${child.label} health timeout`)
}

let token
const studioOutboxCommands = new Set([
  'studio_project_facts', 'studio_wristband_facts', 'studio_delete_facts',
  'codes_retire', 'production_event', 'production_return',
])

const retirementProofs = new Map()
async function request(path, { body, key, authorization = token, headers = {}, signal, legacyRoute = false, captureProof = true } = {}) {
  if (!legacyRoute && path.startsWith('/api/v1/rpc/') && studioOutboxCommands.has(path.slice(12))
      && /^ob-[a-f\d]{8}-[a-f\d]{4}-4[a-f\d]{3}-/i.test(key ?? '')) {
    path = path.replace('/api/v1/rpc/', '/api/v1/studio/outbox/')
  }
  if (captureProof && path === '/api/v1/studio/outbox/codes_retire' && Array.isArray(body?.codes)
      && body.generationProof === undefined && key) {
    const root = key.slice(0, 40).toLowerCase()
    if (!retirementProofs.has(root)) {
      const proof = await request('/api/v1/studio/retirement-proof', { body, authorization, headers })
      if (!proof.ok) return proof
      retirementProofs.set(root, (await proof.json()).generationProof)
    }
    body = { ...body, generationProof: retirementProofs.get(root) }
  }
  return fetch(`${origin}${path}`, {
    method: body === undefined ? 'GET' : 'POST',
    headers: {
      ...(body === undefined ? {} : { 'content-type': 'application/json' }),
      ...(authorization && { authorization: `Bearer ${authorization}` }),
      ...(key && { 'idempotency-key': key }), ...headers,
    },
    body: body === undefined ? undefined : JSON.stringify(body),
    signal: signal ?? AbortSignal.timeout(10_000), redirect: 'error',
  })
}

const rpc = (name, body, key) => request(`/api/v1/rpc/${name}`, { body, key })
const addItem = '/v1/admin/inventory/items'
const item = (code) => ({ code, name: `Fixture stock ${code}`, category: 'Material', specifications: '', uom: 'pcs', minStock: 0 })
const keys = { first: randomUUID(), race: randomUUID(), update: randomUUID(), pending: randomUUID() }
const webhook = '/v1/webhooks/xendit'

const freshStudioKey = () => `ob-${randomUUID()}-0`
const retryKey = (key, suffix = 1) => `${key.slice(0, key.lastIndexOf('-'))}-${suffix}`

function studioOperationKey(createdAt) {
  const buffer = randomBytes(16)
  buffer.writeUIntBE(createdAt, 0, 6)
  buffer[6] = (buffer[6] & 0x0f) | 0x70
  buffer[8] = (buffer[8] & 0x3f) | 0x80
  const id = buffer.toString('hex').replace(/^(........)(....)(....)(....)(............)$/, '$1-$2-$3-$4-$5')
  return `ob-${id}-0`
}

function payment(captureId, amount = 165000.25) {
  if (!providerIds.has(captureId)) providerIds.set(captureId, `py-${randomUUID()}`)
  if (!captureIds.has(captureId)) captureIds.set(captureId, `cap-${randomUUID()}`)
  return {
    event: 'payment.capture', business_id: business, data: {
      business_id: business, payment_id: providerIds.get(captureId), reference_id: 'fixture-order',
      payment_request_id: paymentRequestId, currency: 'IDR', status: 'SUCCEEDED',
      captures: [{ capture_id: captureIds.get(captureId), capture_amount: amount, capture_timestamp: '2026-12-05T10:00:00Z' }],
      metadata: { private: 'f0108-private-payload-canary' },
    },
  }
}

async function rehearseStudioCutover() {
  const legacyApi = process.env.F01_08_LEGACY_API
  if (!legacyApi) return
  const database = 'f0108_cutover'
  await sql(`CREATE DATABASE ${database}`)
  const cutoverEnv = { ...appEnv, DATABASE_URL: appEnv.DATABASE_URL.replace('/postgres', `/${database}`),
    DATA_DIR: join(scratch, 'cutover-data') }
  await mkdir(cutoverEnv.DATA_DIR)
  const oldApi = resolve(legacyApi)
  await run(oldApi, ['migrate'], { env: cutoverEnv, timeout: 25_000 })
  assert.equal(await sql("SELECT max(version) FROM public.schema_migrations WHERE module='system'", database), '2')
  const owner = await run(oldApi, ['create-owner', '--email', email, '--name', 'Fixture Cutover Owner'],
    { env: cutoverEnv, timeout: 20_000 })
  const oldPassword = owner.stdout.match(/^Password:\s+(\S+)\s*$/m)?.[1]
  assert.ok(oldPassword)
  const cutoverSql = await readFile(new URL('../../infra/deployment/prod/studio-cutover.sql', import.meta.url), 'utf8')
  const initialState = await sql(cutoverSql, database)
  assert.match(initialState, /^\d+\|f0108_cutover\|\d+\|[a-f0-9]{32}$/)
  const path = '/api/v1/rpc/studio_project_facts'
  const headers = { 'x-device-id': randomUUID() }
  const pendingQueue = new DatabaseSync(join(scratch, 'cutover-studio.sqlite'))
  const schema = await readFile(new URL('../../services/core/modules/project-file/src/db.rs', import.meta.url), 'utf8')
  pendingQueue.exec(schema.match(/CREATE TABLE sync_outbox \([\s\S]*?\) STRICT;/)[0])
  const enqueue = (payload, key) => pendingQueue.prepare(
    "INSERT INTO sync_outbox (key, kind, scope, body, created_at_ms) VALUES (?, 'project_facts', ?, ?, ?)",
  ).run(key, payload.id, JSON.stringify(payload), Date.now())
  const pending = () => pendingQueue.prepare('SELECT key FROM sync_outbox ORDER BY id').all().map(row => row.key)
  const complete = (key) => pendingQueue.prepare('DELETE FROM sync_outbox WHERE key = ?').run(key)
  const project = (id) => ({ id, name: 'Fixture cutover project', customerId: null, salesOrderId: null, status: 'draft' })
  const drained = project('f0108-cutover-drained')
  const carried = project('f0108-cutover-carried')
  const newProject = project('f0108-cutover-v4')
  const drainedKey = studioOperationKey(Date.now())
  const carriedKey = studioOperationKey(Date.now())
  const upgradedKey = freshStudioKey()
  enqueue(drained, drainedKey)
  enqueue(carried, carriedKey)
  let writer = start(oldApi, 'Pre-cutover writer F01-05', cutoverEnv)
  try {
    await healthy(writer)
    const login = await request('/api/auth/sign-in/email', {
      body: { email, password: oldPassword }, authorization: null,
    })
    assert.equal(login.status, 200)
    token = (await login.json()).token
    assert.equal((await request(path, { body: drained, key: drainedKey, headers })).status, 200)
    complete(drainedKey)
    const lostAck = await request(path, { body: carried, key: carriedKey, headers })
    assert.equal(lostAck.status, 200)
    await lostAck.body.cancel()
    assert.deepEqual(pending(), [carriedKey])
    const historicalReport = { wristbandId: 'f0108-cutover-production', material: 'fixture-unstocked', sheets: 1,
      reference: 'Fixture production before cutover', runKey: randomUUID(), printedAtMs: Date.now() }
    const historicalKey = studioOperationKey(Date.now() - 8 * 24 * 60 * 60 * 1000)
    const historicalOutcome = await (await rpc('production_event', historicalReport, historicalKey)).json()
    assert.deepEqual(historicalOutcome, { held: false })
    assert.equal(await sql(`SELECT count(*) FROM system.idempotency WHERE key='${historicalKey}'`, database), '1')
    await sql(`UPDATE system.idempotency SET created_at_ms=0 WHERE key='${historicalKey}';
      DELETE FROM system.idempotency WHERE key='${historicalKey}' AND created_at_ms < 1`, database)
    const preparedState = await sql(cutoverSql, database)
    assert.notEqual(preparedState, initialState)
    assert.equal(await sql("SELECT count(*) FROM system.idempotency WHERE command='studio_project_facts'", database), '2')

    // The upgraded queue keeps the new item when the old Core has no v4 route.
    enqueue(newProject, upgradedKey)
    assert.equal((await request(path, { body: newProject, key: upgradedKey, headers })).status, 404)
    assert.deepEqual(pending(), [carriedKey, upgradedKey])
    assert.equal(await sql(cutoverSql, database), preparedState)

    await stop(writer)
    await run(resolve(apiPath), ['migrate'], { env: cutoverEnv, timeout: 25_000 })
    assert.equal(await sql(cutoverSql, database), preparedState)
    writer = start(apiPath, 'Post-cutover F01-08 writer', cutoverEnv)
    await healthy(writer)
    const lost = await request(path, { body: carried, key: retryKey(carriedKey), headers })
    assert.equal(lost.status, 409)
    const review = (await lost.json()).text.params.reference.text
    assert.equal((await request(`/api/v1/operations/studio-legacy-replays/${review}/acknowledge`, {
      body: { projectId: carried.id, reason: 'Fixture reconciled the committed write against the saved Studio queue' },
      headers,
    })).status, 204)
    assert.equal((await request(path, { body: carried, key: retryKey(carriedKey, 2), headers })).status, 200)
    complete(carriedKey)
    assert.equal((await request(path, { body: newProject, key: upgradedKey, headers })).status, 200)
    complete(upgradedKey)
    assert.deepEqual(pending(), [])
    assert.equal(await sql("SELECT count(*) FROM studio.projects WHERE id LIKE 'f0108-cutover-%'", database), '3')
    assert.equal(await sql(`SELECT count(*) FROM audit.audit_logs WHERE action='insert'
      AND target_type='studio.projects' AND target_ref->>'id'='${carried.id}'`, database), '1')
    assert.equal((await request(path, {
      body: project('f0108-cutover-binary-left-behind'), key: studioOperationKey(Date.now()), headers,
    })).status, 409)
    assert.equal(await sql("SELECT count(*) FROM studio.projects WHERE id='f0108-cutover-binary-left-behind'", database), '0')
    const changedReport = { ...historicalReport, runKey: randomUUID() }
    const changedRetry = await rpc('production_event', changedReport, retryKey(historicalKey))
    assert.equal(changedRetry.status, 409)
    const productionRef = (await changedRetry.json()).text.params.reference.text
    assert.equal(await sql(`SELECT count(*) FROM studio.production_runs WHERE run_key='${changedReport.runKey}'`, database), '0')
    assert.equal((await request(`/api/v1/operations/studio-legacy-replays/${productionRef}/acknowledge`, {
      body: { request: historicalReport, reason: 'Fixture reconciled the original v7 production item from the old workspace' },
    })).status, 204)
    assert.deepEqual(await (await rpc('production_event', historicalReport, retryKey(historicalKey, 2))).json(), historicalOutcome)
    console.log('PASS F01-05 Studio RPC drains SQLite before cutover, preserves the carried key and resumes exact replay and the v4 queue on F01-08')
  } finally {
    pendingQueue.close()
    await stop(writer)
    token = undefined
  }
}

function deliver(body, supplied = callbackToken) {
  return request(webhook, { body, authorization: null, headers: { 'x-callback-token': supplied } })
}

function deliverExactAmount(body, exact) {
  return fetch(`${origin}${webhook}`, {
    method: 'POST', headers: { 'content-type': 'application/json', 'x-callback-token': callbackToken },
    body: JSON.stringify(body).replace('"capture_amount":165000.25', `"capture_amount":${exact}`),
    signal: AbortSignal.timeout(10_000),
  })
}

try {
  const pwfile = join(scratch, 'pw.txt')
  await writeFile(pwfile, `${password}\n`, { flag: 'wx' })
  await run(bin('initdb'), ['-D', cluster, '-U', 'fixture', '-A', 'scram-sha-256', '--pwfile', pwfile, '--no-locale', '-E', 'UTF8'], { env: baseEnv, timeout: 25_000 })
  await unlink(pwfile)
  await run(bin('pg_ctl'), ['start', '-D', cluster, '-l', join(scratch, 'pg.log'), '-w', '-o',
    `-h 127.0.0.1 -p ${pgPort} -c shared_buffers=16MB -c max_connections=20`], { env: baseEnv, timeout: 25_000 })
  pgStarted = true
  console.log(`PostgreSQL ${await sql('SHOW server_version')}`)
  await rehearseStudioCutover()
  const candidatePlan = (await run(resolve(apiPath), ['migration-plan'], { env: baseEnv, timeout: 5_000 })).stdout
  const rollbackPlan = (await run(resolve(fallbackPath ?? apiPath), ['migration-plan'], { env: baseEnv, timeout: 5_000 })).stdout
  assert.equal(rollbackPlan, candidatePlan, 'The fallback must recognize all candidate migrations before migrating')
  assert.match(candidatePlan, /^system\|3\r?$/m)
  assert.match(candidatePlan, /^studio\|8\r?$/m)
  await sql(`CREATE FUNCTION public.f0108_break_studio_migration() RETURNS event_trigger LANGUAGE plpgsql AS $$
    BEGIN
      IF current_query() LIKE '%CREATE SCHEMA audit%' THEN
        RAISE EXCEPTION 'Synthetic failure between system and hub_data modules';
      END IF;
    END;
    $$;
    CREATE EVENT TRIGGER f0108_break_studio_migration ON ddl_command_start WHEN TAG IN ('CREATE SCHEMA')
    EXECUTE FUNCTION public.f0108_break_studio_migration();`)
  await assert.rejects(run(resolve(apiPath), ['migrate'], { env: appEnv, timeout: 25_000 }))
  assert.equal(await sql("SELECT to_regclass('system.idempotency') IS NULL AND to_regclass('public.schema_migrations') IS NULL"), 't')
  await sql('DROP EVENT TRIGGER f0108_break_studio_migration; DROP FUNCTION public.f0108_break_studio_migration()')
  console.log('PASS module failure rolls back the earlier schema and migration history')
  await run(resolve(apiPath), ['migrate'], { env: appEnv, timeout: 25_000 })
  assert.equal(await sql("SELECT max(version) FROM public.schema_migrations WHERE module='system'"), '3')
  const fixtureSql = await readFile(new URL('../../services/core/platform/tests/durable_work.sql', import.meta.url), 'utf8')
  await sql(fixtureSql)
  console.log('PASS storage fixture on native PostgreSQL')

  await sql("SELECT system.enqueue_outbox('fixture-lock', 'test.v1', 'native-lock', NULL, NULL, NULL, '{}')")
  const lockClaim = "SELECT id FROM system.claim_job('fixture-lock', 30)"
  const holder = sql(`BEGIN; ${lockClaim}; SELECT pg_sleep(2) /* f0108-lock-window */; COMMIT;`)
  await eventually(async () => await sql(
    "SELECT count(*) FROM pg_stat_activity WHERE pid <> pg_backend_pid() AND wait_event='PgSleep' AND query LIKE '%f0108-lock-window%'",
  ) === '1', 'First claimant never acquired a native row lock')
  assert.equal(await sql(lockClaim), '', 'Second connection must skip the locked job')
  assert.match(await holder, /^[a-f0-9-]{36}$/)
  assert.equal(await sql(lockClaim), '', 'Second connection must respect the committed lease')
  console.log('PASS concurrent claim skips the locked job on a second PostgreSQL connection')

  const owner = await run(resolve(apiPath), ['create-owner', '--email', email, '--name', 'Fixture Owner'], { env: appEnv, timeout: 20_000 })
  const credential = owner.stdout.match(/^Password:\s+(\S+)\s*$/m)?.[1]
  assert.ok(credential, 'Owner command did not produce a synthetic password')
  let api = start(apiPath, 'Core API')
  await healthy(api)
  const signIn = async () => {
    const response = await request('/api/auth/sign-in/email', { body: { email, password: credential }, authorization: null })
    assert.equal(response.status, 200, 'Synthetic owner sign-in')
    token = (await response.json()).token
    assert.ok(token, 'Synthetic sign-in token')
  }
  await signIn()

  const first = await request(addItem, { body: item('F0108-RESTART'), key: keys.first })
  assert.equal(first.status, 201)
  await first.body.cancel()
  const pending = await sql(`SELECT j.id FROM system.jobs j JOIN system.outbox_events e ON e.id=j.outbox_id
     WHERE e.request_key='${keys.first}' AND j.state='pending'`)
  assert.match(pending, /^[a-f0-9-]{36}$/)
  await stop(api)
  api = start(apiPath, 'Restarted Core API')
  await healthy(api)
  const sseStop = new AbortController()
  const eventResponse = await request('/api/v1/events', { signal: sseStop.signal })
  assert.equal(eventResponse.status, 200)
  const reader = eventResponse.body.getReader()
  const streamRead = (async () => {
    const decoder = new TextDecoder()
    let buffer = ''
    for (;;) {
      const { done, value } = await reader.read()
      assert.equal(done, false, 'SSE ended before delivering the Worker refresh')
      buffer += decoder.decode(value, { stream: true })
      if (/event:\s*changed\s+data:\s*\{"topic":"inventory"\}/.test(buffer)) return
    }
  })()
  streamRead.catch(() => {})
  let worker = start(workerPath, 'Core Worker')
  try {
    await Promise.race([streamRead, delay(10_000).then(() => assert.fail('Worker SSE timeout'))])
  } finally {
    sseStop.abort()
    await reader.cancel().catch(() => {})
  }
  assert.equal(await sql(`SELECT state::text FROM system.jobs WHERE id='${pending}'`), 'succeeded')
  assert.equal(await sql("SELECT revision FROM system.refresh_topics WHERE topic='inventory'"), '1')
  const replay = await rpc('add_inventory_item', { input: item('F0108-RESTART') }, keys.first)
  assert.equal(replay.status, 200)
  const original = await replay.json()
  const changed = { ...item('F0108-RESTART'), name: 'Different' }
  assert.equal((await request(addItem, { body: changed, key: keys.first })).status, 409)
  assert.equal((await rpc('add_inventory_item', { input: changed }, keys.first)).status, 409)
  console.log('PASS commit, API restart, Worker delivery, live SSE, resource-to-RPC replay, changed parameters')

  const raceItem = item('F0108-RACE')
  const [rest, old] = await Promise.all([
    request(addItem, { body: raceItem, key: keys.race }),
    rpc('add_inventory_item', { input: raceItem }, keys.race),
  ])
  assert.deepEqual([rest.status, old.status], [201, 200])
  assert.equal((await rest.json()).id, (await old.json()).id)
  assert.equal(await sql(`SELECT count(*) FROM system.outbox_events WHERE request_key='${keys.race}'`), '1')
  assert.equal(await sql("SELECT count(*) FROM inventory.items WHERE code='F0108-RACE'"), '1')

  const update = { id: original.id, input: { ...item('F0108-RESTART'), name: 'Updated once' } }
  const updated = await rpc('update_inventory_item', update, keys.update)
  assert.equal(updated.status, 200)
  assert.equal((await updated.json()).name, 'Updated once')
  assert.equal((await rpc('update_inventory_item', update, keys.update)).status, 200)
  assert.equal((await rpc('update_inventory_item', { ...update, input: changed }, keys.update)).status, 409)
  assert.equal(await sql(`SELECT count(*) FROM system.outbox_events WHERE request_key='${keys.update}'`), '1')
  await stop(worker)
  const stockKey = randomUUID()
  const stock = { id: original.id, input: { direction: 'in', quantity: 2, unitCost: 1000, reference: 'F0108', note: '' } }
  assert.equal((await rpc('record_inventory_stock_movement', stock, stockKey)).status, 200)
  assert.equal((await rpc('record_inventory_stock_movement', { input: { ...stock.input }, id: stock.id }, stockKey)).status, 200)
  assert.equal((await rpc('record_inventory_stock_movement', { ...stock, input: { ...stock.input, quantity: 3 } }, stockKey)).status, 409)
  assert.equal((await sql("SELECT count(*) FROM inventory.stock_movements WHERE reference='F0108'")), '1')
  const stockJob = await sql(`SELECT j.id FROM system.jobs j JOIN system.outbox_events e ON e.id=j.outbox_id
    WHERE e.request_key='${stockKey}' AND e.event_type='rpc.changed.v1' AND j.state='pending'`)
  assert.match(stockJob, /^[a-f0-9-]{36}$/)
  assert.equal(await sql(`SELECT data->'topics' FROM system.outbox_events WHERE request_key='${stockKey}'`),
    '["inventory", "finance"]')
  await stop(api)
  api = start(apiPath, 'API after multi-topic stock commit')
  await healthy(api)
  const stockSignal = new AbortController()
  const stockStream = await request('/api/v1/events', { signal: stockSignal.signal })
  const stockReader = stockStream.body.getReader()
  const observed = (async () => {
    const decoder = new TextDecoder()
    let buffer = ''
    while (!/event:\s*changed\s+data:\s*\{"topic":"finance"\}/.test(buffer)) {
      const next = await stockReader.read()
      assert.equal(next.done, false)
      buffer += decoder.decode(next.value, { stream: true })
    }
  })()
  observed.catch(() => {})
  try {
    worker = start(workerPath, 'Worker after multi-topic stock commit')
    await Promise.race([observed, delay(10_000).then(() => assert.fail('Finance SSE timeout'))])
    assert.equal(await sql(`SELECT state FROM system.jobs WHERE id='${stockJob}'`), 'succeeded')
  } finally {
    stockSignal.abort()
    await stockReader.cancel().catch(() => {})
  }
  console.log('PASS stock and finance refresh intents survive API restart before Worker dispatch')
  console.log('PASS concurrent RPC/API one effect and additive update fingerprint')

  const facts = { id: 'f0108-guard-project', name: 'Fixture project', customerId: null, salesOrderId: null, status: 'in_progress' }
  const factsPath = '/api/v1/rpc/studio_project_facts'
  const factsKey = randomUUID()
  const device = { 'x-device-id': randomUUID() }
  const otherDevice = randomUUID()
  assert.equal((await request(factsPath, { body: facts, key: factsKey, headers: device })).status, 200)
  await sql(`INSERT INTO studio.locks (project_id,user_id,device_id,device_name,since_ms)
             SELECT 'f0108-guard-project',id,'${device['x-device-id']}','Fixture Holder',0 FROM accounts.users WHERE email='${email}'`)
  assert.equal((await request(factsPath, { body: facts, key: factsKey, headers: device })).status, 200)
  await sql(`UPDATE studio.locks SET device_id='${otherDevice}' WHERE project_id='f0108-guard-project'`)
  assert.equal((await request(factsPath, { body: facts, key: factsKey, headers: device })).status, 409)
  const lockedKey = randomUUID()
  const locked = await request(factsPath, { body: facts, key: lockedKey, headers: device })
  assert.equal(locked.status, 409)
  assert.equal((await locked.json()).text.key, 'error.studio.locked')
  assert.equal(await sql(`SELECT count(*) FROM system.idempotency WHERE key='${lockedKey}'`), '0')
  await sql(`UPDATE studio.locks SET device_id='${device['x-device-id']}' WHERE project_id='f0108-guard-project'`)
  assert.equal((await request(factsPath, { body: facts, key: lockedKey, headers: device })).status, 200)
  console.log('PASS cached Studio outcome checks valid device locks and temporary refusal allows same-key retry')

  assert.equal((await deliver(payment('capture-a'), 'wrong-fixture-token')).status, 401)
  const otherMerchant = payment('capture-a')
  otherMerchant.data.business_id = 'fixture-other-merchant'
  assert.equal((await deliver(otherMerchant)).status, 403)
  assert.equal(await sql('SELECT count(*) FROM system.inbox_events WHERE source=\'xendit\''), '0')
  assert.equal((await deliverExactAmount(payment('capture-a'), '1e-1024')).status, 422)
  const duplicate = await Promise.all([
    deliverExactAmount(payment('capture-a'), '9007199254740993.25'),
    deliverExactAmount(payment('capture-a'), '900719925474099325e-2'),
  ])
  assert.deepEqual(duplicate.map((response) => response.status), [204, 204])
  assert.equal(await sql('SELECT count(*) FROM system.inbox_events WHERE source=\'xendit\''), '1')
  assert.equal(await sql("SELECT count(*) FROM system.inbox_events WHERE source='xendit' AND conflict_at IS NOT NULL"), '0')
  assert.equal(await sql("SELECT jsonb_typeof(data->'capture_amount') || ':' || (data->>'capture_amount') FROM system.inbox_events WHERE source='xendit'"),
    'number:9007199254740993.25')
  assert.equal((await deliverExactAmount(payment('capture-a'), '9007199254740993.26')).status, 204)
  assert.equal((await deliver(payment('capture-b'))).status, 204)
  await eventually(async () => await sql("SELECT count(*) FROM system.outbox_events WHERE event_type='payments.capture_observed.v1'") === '2', 'Worker did not promote both distinct captures')
  assert.equal(await sql("SELECT count(*) FROM system.inbox_events WHERE source='xendit' AND conflict_at IS NOT NULL"), '1')
  assert.equal(await sql("SELECT count(*) FROM system.inbox_events WHERE source='xendit' AND data ? 'metadata'"), '0')
  const conflict = await sql("SELECT id FROM system.inbox_events WHERE source='xendit' AND conflict_at IS NOT NULL")
  assert.deepEqual(await (await request(`/api/v1/operations/jobs/${conflict}`)).json(),
    { reference: conflict, category: 'fingerprint_conflict', state: 'review', attempts: 0 })
  console.log('PASS authenticated synthetic inbox deduplicates equal exact decimals and detects a cent change beyond binary-float precision')
  const lookupId = async (capture) => sql(`SELECT j.id FROM system.jobs j JOIN system.outbox_events e ON e.id=j.outbox_id
    WHERE j.consumer='payments.reconcile' AND e.data->>'capture_id'='${captureIds.get(capture)}'`)
  const lookupA = await lookupId('capture-a')
  const lookupB = await lookupId('capture-b')
  await eventually(async () => await sql(`SELECT count(*) FROM system.jobs WHERE id IN ('${lookupA}', '${lookupB}')
    AND provider_observation IN ('matched', 'mismatch')`) === '2', 'Lookup did not record both observations')
  assert.equal(await sql(`SELECT state || ':' || attempts FROM system.jobs WHERE id='${lookupA}'`), 'succeeded:2')
  const rejectedLookup = `/api/v1/operations/jobs/${lookupB}`
  assert.deepEqual(await (await request(rejectedLookup)).json(), {
    reference: lookupB, category: 'rejected', state: 'failed', attempts: 1, observation: 'mismatch',
  })
  providerFixed = true
  assert.equal((await request(`${rejectedLookup}/replay`, { body: { reason: 'Fixture verifies provider correction' } })).status, 202)
  await eventually(async () => await sql(`SELECT provider_observation FROM system.jobs WHERE id='${lookupB}'`) === 'matched',
    'Replayed read did not match the original capture')
  for (const id of providerIds.values()) {
    const requests = providerRequests.filter((request) => request.path === `/v3/payments/${id}`)
    assert.equal(requests.length, 2)
    assert.ok(requests.every((request) => request.authorized && request.method === 'GET' && request.version === '2024-11-11'))
  }
  for (const privateValue of [lookupKey, providerCanary, ...providerIds.values()]) {
    assert.ok(!worker.output.join('').includes(privateValue))
    assert.ok(!(await (await request(rejectedLookup)).text()).includes(privateValue))
  }
  console.log('PASS authorized provider lookup retries one GET per attempt on the original reference and stores redacted outcomes')

  await stop(worker)
  assert.equal((await deliverExactAmount(payment('capture-crash'), '1e-1022')).status, 204)
  const crashPayment = providerIds.get('capture-crash')
  assert.equal(providerRequests.filter((request) => request.path.endsWith(crashPayment)).length, 0)
  worker = start(workerPath, 'Worker before forced provider recovery')
  await eventually(() => providerRequests.some((request) => request.path.endsWith(crashPayment)), 'First lookup did not reach provider')
  const crashLookup = await lookupId('capture-crash')
  assert.equal(await sql(`SELECT state FROM system.jobs WHERE id='${crashLookup}'`), 'leased')
  await stop(worker)
  assert.equal(await sql(`SELECT count(*) FROM system.jobs WHERE id='${crashLookup}' AND provider_observation IS NULL`), '1')
  await sql(`UPDATE system.jobs SET lease_until=clock_timestamp()-interval '1 second' WHERE id='${crashLookup}'`)
  worker = start(workerPath, 'Worker after forced provider recovery')
  await eventually(async () => await sql(`SELECT provider_observation FROM system.jobs WHERE id='${crashLookup}'`) === 'matched',
    'Replacement Worker did not resolve outcome')
  assert.equal(await lookupId('capture-crash'), crashLookup)
  assert.equal(providerRequests.filter((request) => request.path === `/v3/payments/${crashPayment}`).length, 2)
  assert.equal(await sql(`SELECT state || ':' || attempts FROM system.jobs WHERE id='${crashLookup}'`), 'succeeded:2')
  await stop(worker)
  console.log('PASS provider GET recovers on the same job and payment reference after Worker termination before settlement')

  assert.equal((await request(addItem, { body: item('F0108-REPLAY'), key: keys.pending })).status, 201)
  const failed = await sql(`UPDATE system.jobs j SET state='failed', failure='rejected' FROM system.outbox_events e
     WHERE e.id=j.outbox_id AND e.request_key='${keys.pending}' RETURNING j.id`)
  assert.match(failed, /^[a-f0-9-]{36}$/)
  const ops = `/api/v1/operations/jobs/${failed}`
  assert.equal((await request(ops, { authorization: null })).status, 401)
  assert.deepEqual(await (await request(ops)).json(), { reference: failed, category: 'rejected', state: 'failed', attempts: 0 })
  const replayBody = { reason: 'Synthetic recovery drill' }
  assert.equal((await request(`${ops}/replay`, { body: replayBody, authorization: null })).status, 401)
  await sql("UPDATE accounts.users SET role='staff' WHERE email='owner-f01-08@example.invalid'")
  assert.equal((await request(ops)).status, 403)
  assert.equal((await request(`${ops}/replay`, { body: replayBody })).status, 403)
  await sql("UPDATE accounts.users SET role='owner' WHERE email='owner-f01-08@example.invalid'")
  assert.equal((await request(`${ops}/replay`, { body: replayBody })).status, 202)
  assert.equal((await request(`${ops}/replay`, { body: replayBody })).status, 409)
  worker = start(workerPath, 'Restarted Worker')
  await eventually(async () => await sql(`SELECT state FROM system.jobs WHERE id='${failed}'`) === 'succeeded', 'Replay did not finish')
  assert.equal(await sql(`SELECT count(*) FROM system.job_replays WHERE job_id='${failed}'`), '1')
  assert.ok(!api.output.join('').includes(callbackToken))
  assert.ok(!api.output.join('').includes('f0108-private-payload-canary'))
  console.log('PASS redacted operator lookup, denial, audited replay, restart and one completed job')

  const registration = { wristbandId: 'f8-band', projectId: 'f8-project', source: 'manual', codes: ['F8A', 'F8B', 'F8C'] }
  assert.equal((await rpc('codes_register', registration)).status, 200)
  const studioKey = freshStudioKey()
  const retirement = { wristbandId: 'f8-band', codes: ['F8A', 'F8B'] }
  assert.equal(await (await rpc('codes_retire', retirement, studioKey)).json(), null)
  assert.equal((await rpc('codes_register', { ...registration, codes: ['F8A'] })).status, 200)
  const studioReplay = await rpc('codes_retire', { ...retirement, codes: ['F8B'] }, studioKey)
  assert.equal(studioReplay.status, 409)
  assert.equal((await rpc('codes_retire', { ...retirement, wristbandId: 'f8-other-band' }, studioKey)).status, 409)
  assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='F8A'"), 'active')
  const studioSuffix = `${studioKey.slice(0, -1)}1`
  assert.equal((await rpc('codes_retire', { ...retirement, codes: ['F8A'] }, studioSuffix)).status, 409)
  assert.equal((await rpc('codes_retire', { ...retirement, codes: null }, studioSuffix)).status, 409)
  assert.equal(await (await rpc('codes_retire', retirement, studioSuffix)).json(), null)
  assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='F8A'"), 'active')
  const proofBody = { wristbandId: retirement.wristbandId, codes: ['F8A'] }
  const proof = await rpc('codes_retire', proofBody, studioSuffix) // still a changed request
  assert.equal(proof.status, 409)
  const frozenRoot = freshStudioKey()
  const oldGeneration = (await (await request('/api/v1/studio/retirement-proof', { body: proofBody })).json()).generationProof
  assert.equal(typeof oldGeneration, 'string')
  assert.equal((await rpc('codes_register', { ...registration, codes: ['F8A'] })).status, 200)
  const staleFirstDelivery = await rpc('codes_retire', { ...proofBody, generationProof: oldGeneration }, frozenRoot)
  assert.equal(staleFirstDelivery.status, 409)
  assert.match((await staleFirstDelivery.json()).text.params.reference.text, /^[a-f0-9-]{36}$/)
  assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='F8A'"), 'active')
  console.log('PASS reconsidered code remains active when first mutating send of a stale retirement arrives without a prior claim')

  const offlineRetirement = { wristbandId: registration.wristbandId, codes: ['F8-OFFLINE'] }
  const offlineRegistration = { ...registration, codes: offlineRetirement.codes }
  assert.equal((await rpc('codes_register', offlineRegistration)).status, 200)
  const offlineKey = freshStudioKey()
  const enqueuedBody = JSON.stringify(offlineRetirement)
  const initialGeneration = await sql("SELECT xmin::text FROM studio.issued_codes WHERE code='F8-OFFLINE'")
  // The pending intent has no proof. A later registration commits before the
  // first possible proof query, and Studio must send exactly what was queued.
  assert.equal((await rpc('codes_register', offlineRegistration)).status, 200)
  const newerGeneration = await sql("SELECT xmin::text FROM studio.issued_codes WHERE code='F8-OFFLINE'")
  assert.notEqual(newerGeneration, initialGeneration)
  const lateProof = await request('/api/v1/studio/retirement-proof', { body: offlineRetirement })
  assert.equal(lateProof.status, 200)
  assert.match((await lateProof.json()).generationProof, /^[a-f0-9]{64}:(?:[a-f0-9]{64})*$/)
  const sendOffline = (key) => request('/api/v1/studio/outbox/codes_retire', {
    key, body: JSON.parse(enqueuedBody), captureProof: false,
  })
  const offlineFirst = await sendOffline(offlineKey)
  assert.equal(offlineFirst.status, 409)
  const offlineReview = (await offlineFirst.json()).text.params.reference.text
  assert.match(offlineReview, /^[a-f0-9-]{36}$/)
  const offlineRetry = await sendOffline(retryKey(offlineKey))
  assert.equal(offlineRetry.status, 409)
  assert.equal((await offlineRetry.json()).text.params.reference.text, offlineReview)
  assert.equal(await sql("SELECT status || ':' || xmin::text FROM studio.issued_codes WHERE code='F8-OFFLINE'"), `active:${newerGeneration}`)
  console.log('PASS offline retirement enqueued before the first available proof cannot retire a later registration')
  for (const source of ['manual', 'imported']) {
    const code = `F8-REISSUE-${source}`
    const issue = { ...registration, source, codes: [code] }
    const retire = { ...retirement, codes: [code] }
    for (let cycle = 0; cycle < 2; cycle++) {
      assert.equal((await rpc('codes_register', issue)).status, 200)
      assert.equal(await sql(`SELECT status FROM studio.issued_codes WHERE code='${code}'`), 'active')
      assert.equal(await (await rpc('codes_retire', retire, freshStudioKey())).json(), null)
      assert.equal(await sql(`SELECT status FROM studio.issued_codes WHERE code='${code}'`), 'retired')
    }
  }
  console.log('PASS fresh Studio operations can retire reissued manual and imported codes, and an old retry leaves a newer activation intact')
  // Make the device clock appear to be ahead. The missing key needs server evidence anyway.
  await sql("INSERT INTO studio.issued_codes (code,wristband_id,project_id,source,status,issued_at_ms) VALUES ('F8-UNKNOWN','f8-band','f8-project','manual','active',0)")
  const staleStudioKey = studioOperationKey(Date.now() + 8 * 24 * 60 * 60 * 1000)
  const staleStudioBody = { ...retirement, codes: ['F8-UNKNOWN'] }
  const studioReview = await rpc('codes_retire', staleStudioBody, staleStudioKey)
  assert.equal(studioReview.status, 409)
  assert.equal((await rpc('add_inventory_item', { input: item('F0108-KEY-OWNERSHIP') }, staleStudioKey)).status, 409)
  assert.equal(await sql(`SELECT command || ':' || status FROM system.idempotency WHERE key='${staleStudioKey}'`), 'codes_retire:0')
  const substitute = { ...staleStudioBody, codes: ['F8C'] }
  assert.equal((await rpc('codes_retire', substitute, staleStudioKey)).status, 409)
  assert.equal((await rpc('codes_retire', substitute, `${staleStudioKey.slice(0, -1)}1`)).status, 409)
  assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='F8C'"), 'active')
  const reviewId = (await studioReview.json()).text.params.reference.text
  assert.match(reviewId, /^[a-f0-9-]{36}$/)
  assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='F8-UNKNOWN'"), 'active')
  assert.equal((await request(`/api/v1/operations/studio-retirements/${reviewId}/dismiss`,
    { body: { reason: 'Retain the reactivated code' } })).status, 204)
  const studioRetryKey = `${staleStudioKey.slice(0, -1)}1`
  assert.equal(await (await rpc('codes_retire', staleStudioBody, studioRetryKey)).json(), null)
  assert.equal(await (await rpc('codes_retire', staleStudioBody, staleStudioKey)).json(), null)
  assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='F8-UNKNOWN'"), 'active')
  // A following request with an old device timestamp can rely on proven first registration.
  const firstStudioKey = freshStudioKey()
  const nextStudio = { ...retirement, codes: ['F8C'] }
  await sql(`INSERT INTO studio.locks (project_id,user_id,device_id,device_name,since_ms)
    SELECT 'f8-project',id,'${otherDevice}','Fixture Other PC',0 FROM accounts.users WHERE email='${email}'`)
  const lostLock = await request('/api/v1/rpc/codes_retire', { body: nextStudio, key: firstStudioKey, headers: device })
  assert.equal(lostLock.status, 409)
  assert.equal((await lostLock.json()).text.key, 'error.studio.locked')
  assert.equal((await rpc('codes_retire', nextStudio)).status, 409)
  assert.equal((await rpc('codes_retire', nextStudio, randomUUID())).status, 409)
  assert.equal((await rpc('codes_retire', { ...nextStudio, codes: null })).status, 409)
  assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='F8C'"), 'active')
  assert.equal(await sql(`SELECT count(*) FROM system.idempotency WHERE key='${firstStudioKey}'`), '0')
  await sql("DELETE FROM studio.locks WHERE project_id='f8-project'")
  assert.equal(await (await rpc('codes_retire', nextStudio, firstStudioKey)).json(), null)
  assert.equal(await sql(`SELECT replay_projects::text FROM system.idempotency WHERE key='${firstStudioKey}'`), '{f8-project}')
  await sql(`INSERT INTO studio.locks (project_id,user_id,device_id,device_name,since_ms)
    SELECT 'f8-project',id,'${otherDevice}','Fixture Other PC',0 FROM accounts.users WHERE email='${email}'`)
  const retirementSuffix = `${firstStudioKey.slice(0, -1)}1`
  const forbiddenAck = await request('/api/v1/rpc/codes_retire', { body: nextStudio, key: retirementSuffix, headers: device })
  assert.equal(forbiddenAck.status, 409)
  assert.equal((await forbiddenAck.json()).text.key, 'error.studio.locked')
  await sql("DELETE FROM studio.locks WHERE project_id='f8-project'")
  assert.equal(await (await rpc('codes_retire', nextStudio, retirementSuffix)).json(), null)
  assert.equal(await (await rpc('codes_retire', nextStudio, firstStudioKey)).json(), null)
  assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='F8C'"), 'retired')
  assert.equal(await (await rpc('codes_retire', { ...retirement, codes: ['F8A'] })).json(), null)
  assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='F8A'"), 'retired')
  console.log('PASS Studio retains replay compatibility and current project authorization fences automatic retirement')

  const bulkProject = 'fixture-bulk-project'
  assert.equal((await request(factsPath, { body: { ...facts, id: bulkProject }, headers: device })).status, 200)
  const bulkFacts = { id: 'fixture-bulk-band', projectId: bulkProject, name: 'Fixture legacy band', material: '',
    quantity: 1, printedLastRow: null, exportLocked: false, status: 'in_progress', issuedCodes: 1, exportRuns: [] }
  const receiptBand = { ...bulkFacts, id: 'fixture-receipt-band' }
  const receiptRequest = (name, body, key) => request(`/api/v1/rpc/${name}`, { body, key, headers: device })
  async function pairedDelete(wristbandId, sourceProjectId, key = freshStudioKey()) {
    const deleteRoot = key.slice(3, -2)
    const proof = await request('/api/v1/studio/wristband-delete-proof', {
      body: { wristbandId, sourceProjectId, deleteRoot }, headers: device,
    })
    assert.equal(proof.status, 200)
    const { generationProof } = await proof.json()
    assert.match(generationProof, /^[a-f0-9]{64}$/)
    return { key, body: { wristbandId, sourceProjectId, generationProof },
      retirement: { wristbandId, sourceProjectId, deleteRoot, codes: null } }
  }
  async function pairedProjectDelete(projectId, children) {
    const key = freshStudioKey()
    const deleteRoot = key.slice(3, -2)
    const deleteDependencies = Object.fromEntries(children.map(child =>
      [child.body.wristbandId, child.key.slice(3, -2)]))
    const proof = await request('/api/v1/studio/project-delete-proof', {
      body: { projectId, deleteRoot, deleteDependencies }, headers: device,
    })
    assert.equal(proof.status, 200)
    const { generationProof } = await proof.json()
    assert.match(generationProof, /^[a-f0-9]{64}$/)
    return { key, body: { projectId, deleteDependencies, generationProof } }
  }
  assert.equal((await receiptRequest('studio_wristband_facts', receiptBand, freshStudioKey())).status, 200)
  const registeredReceipt = await (await receiptRequest('codes_register', {
    wristbandId: receiptBand.id, projectId: bulkProject, source: 'manual',
    codes: ['FIX-KEEP', 'FIX-DROP', 'FIX-REVIEW'], captureRetirementProof: true,
  })).json()
  const [retirementReceipt] = registeredReceipt.rollbackRetirements
  assert.deepEqual(registeredReceipt.taken, [])
  assert.match(retirementReceipt.generationProof, /^[a-f0-9]{64}:(?:[a-f0-9]{64})*$/)
  const bandGeneration = () => sql(`SELECT retirement_scope::text FROM studio.wristbands WHERE id='${receiptBand.id}'`)
  const beforeFacts = await bandGeneration()
  assert.equal((await receiptRequest('studio_wristband_facts', {
    ...receiptBand, name: 'Reimport batch', quantity: 3,
  }, freshStudioKey())).status, 200)
  assert.equal(await bandGeneration(), beforeFacts)
  const keepGeneration = await sql("SELECT xmin::text FROM studio.issued_codes WHERE code='FIX-KEEP'")
  assert.equal((await receiptRequest('codes_register', {
    wristbandId: receiptBand.id, projectId: bulkProject, source: 'manual', codes: ['FIX-KEEP'],
  })).status, 200)
  assert.notEqual(await sql("SELECT xmin::text FROM studio.issued_codes WHERE code='FIX-KEEP'"), keepGeneration)
  const retirementReceiptKey = freshStudioKey()
  const retainedCodes = { ...retirementReceipt, keepCodes: ['FIX-KEEP', 'FIX-REVIEW'] }
  assert.equal((await receiptRequest('codes_retire', retainedCodes, retirementReceiptKey)).status, 200)
  assert.equal((await receiptRequest('codes_retire', { ...retainedCodes, reviewOnly: true }, retryKey(retirementReceiptKey))).status, 200)
  assert.equal(await sql("SELECT string_agg(code || ':' || status, ',' ORDER BY code) FROM studio.issued_codes WHERE code IN ('FIX-KEEP','FIX-DROP','FIX-REVIEW')"),
    'FIX-DROP:retired,FIX-KEEP:active,FIX-REVIEW:active')

  const reservedReceipt = await (await receiptRequest('codes_reserve_range', {
    wristbandId: receiptBand.id, projectId: bulkProject, codes: ['FIX-RESERVE'], captureRetirementProof: true,
  })).json()
  const [unusedReceipt] = reservedReceipt.rollbackRetirements
  assert.equal((await receiptRequest('codes_retire', unusedReceipt, freshStudioKey())).status, 200)
  assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='FIX-RESERVE'"), 'retired')
  const originalReceipt = (await (await receiptRequest('codes_register', {
    wristbandId: receiptBand.id, projectId: bulkProject, source: 'manual',
    codes: ['FIX-REVIEW'], captureRetirementProof: true,
  })).json()).rollbackRetirements[0]
  const reviewOnlyKey = freshStudioKey()
  const noPriorDelivery = await receiptRequest('codes_retire', { ...originalReceipt, reviewOnly: true }, reviewOnlyKey)
  assert.equal(noPriorDelivery.status, 409)
  const reviewRef = (await noPriorDelivery.json()).text.params.reference.text
  assert.match(reviewRef, /^[a-f0-9-]{36}$/)
  const guarded = await receiptRequest('codes_retire', originalReceipt, retryKey(reviewOnlyKey))
  assert.equal(guarded.status, 409)
  assert.equal((await guarded.json()).text.params.reference.text, reviewRef)
  const alternateProject = 'fixture-receipt-alternate'
  assert.equal((await request(factsPath, { body: { ...facts, id: alternateProject }, headers: device })).status, 200)
  const initialReviewScope = await bandGeneration()
  const initialReviewCode = await sql("SELECT xmin::text FROM studio.issued_codes WHERE code='FIX-REVIEW'")
  for (const projectId of [alternateProject, bulkProject]) {
    assert.equal((await receiptRequest('studio_wristband_facts', {
      ...receiptBand, projectId,
    }, freshStudioKey())).status, 200)
  }
  assert.notEqual(await bandGeneration(), initialReviewScope)
  assert.equal(await sql("SELECT xmin::text FROM studio.issued_codes WHERE code='FIX-REVIEW'"), initialReviewCode)
  assert.equal((await request(`/api/v1/operations/studio-retirements/${reviewRef}/retire`, {
    body: { projectId: bulkProject, reason: 'Fixture attempts to use a stale scope snapshot' }, headers: device,
  })).status, 409)
  assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='FIX-REVIEW'"), 'active')
  console.log('PASS retained code re-registration preserves subset retirement and an A→B→A move invalidates an Owner review snapshot')

  const scopedRegistration = { wristbandId: receiptBand.id, projectId: bulkProject, source: 'manual',
    captureRetirementProof: true, codes: ['FIX-REG-LOST'] }
  const registrationPath = '/api/v1/studio/registrations/codes_register'
  const recoveryPath = '/api/v1/studio/registration-receipts/codes_register'
  const gate = 'fixture-registration-retirement-commit'
  await sql(`CREATE FUNCTION public.fixture_pause_receipt() RETURNS trigger LANGUAGE plpgsql AS $$
    BEGIN
      IF NEW.code IN ('FIX-REG-LOST', 'FIX-REJ-NEW') THEN
        PERFORM pg_advisory_xact_lock(hashtext('${gate}'));
      END IF;
      RETURN NEW;
    END $$;
    CREATE TRIGGER fixture_pause_receipt BEFORE INSERT OR UPDATE ON studio.issued_codes
    FOR EACH ROW EXECUTE FUNCTION public.fixture_pause_receipt()`)
  const registrationKey = randomUUID()
  let recovered
  let release = await blockCommit(gate)
  const registrationConnection = new AbortController()
  try {
    const rejected = assert.rejects(request(registrationPath, {
      body: scopedRegistration, key: registrationKey, headers: device, signal: registrationConnection.signal,
    }), { name: 'AbortError' })
    rejected.catch(() => {})
    await eventually(async () => await sql(`SELECT count(*) FROM pg_stat_activity
      WHERE wait_event = 'advisory' AND query LIKE 'INSERT INTO studio.issued_codes%'`) === '1',
    'Registration did not pause before commit')
    registrationConnection.abort()
    await rejected
    assert.equal(await sql("SELECT count(*) FROM studio.issued_codes WHERE code='FIX-REG-LOST'"), '0')
    recovered = request(recoveryPath, { body: scopedRegistration, key: registrationKey, headers: device })
  } finally {
    registrationConnection.abort()
    await release()
  }
  const recoveredReply = await recovered
  assert.equal(recoveredReply.status, 200)
  const recoveredRegistration = await recoveredReply.json()
  const recoveredRetirement = recoveredRegistration.rollbackRetirements[0]
  assert.deepEqual(recoveredRetirement.codes, ['FIX-REG-LOST'])
  const recoveredVersion = await sql("SELECT xmin::text FROM studio.issued_codes WHERE code='FIX-REG-LOST'")
  assert.deepEqual(await (await request(registrationPath, {
    body: scopedRegistration, key: registrationKey, headers: device,
  })).json(), recoveredRegistration)
  assert.equal(await sql("SELECT xmin::text FROM studio.issued_codes WHERE code='FIX-REG-LOST'"), recoveredVersion)

  const neverRegistered = { ...scopedRegistration, codes: ['FIX-REG-CANCELLED'] }
  const neverKey = randomUUID()
  const cancelled = await (await request(recoveryPath, { body: neverRegistered, key: neverKey, headers: device })).json()
  assert.deepEqual(cancelled, { rollbackRetirements: [], registrationCancelled: true })
  assert.deepEqual(await (await request(registrationPath, { body: neverRegistered, key: neverKey, headers: device })).json(), cancelled)
  assert.equal(await sql("SELECT count(*) FROM studio.issued_codes WHERE code='FIX-REG-CANCELLED'"), '0')
  console.log('PASS a keyed registration receipt survives a lost ACK and a receipt-only lookup fences a delayed registration')

  const reservePath = '/api/v1/studio/registrations/codes_reserve_range'
  const reserveRecoveryPath = '/api/v1/studio/registration-receipts/codes_reserve_range'
  const refusedRange = { wristbandId: 'fixture-rollback-range', projectId: bulkProject,
    captureRetirementProof: true, codes: ['FIX-REJ-NEW', 'FIX-KEEP'] }
  const refusedKey = randomUUID()
  const refusedConnection = new AbortController()
  release = await blockCommit(gate)
  let recoveredRefusal
  try {
    const rejected = assert.rejects(request(reservePath, { body: refusedRange, key: refusedKey,
      headers: device, signal: refusedConnection.signal }), { name: 'AbortError' })
    rejected.catch(() => {})
    await eventually(async () => await sql(`SELECT count(*) FROM pg_stat_activity
      WHERE wait_event='advisory' AND query LIKE 'INSERT INTO studio.issued_codes%'`) === '1',
    'Range reservation did not pause before its rejection')
    refusedConnection.abort()
    await rejected
    recoveredRefusal = request(reserveRecoveryPath, { body: refusedRange, key: refusedKey, headers: device })
  } finally {
    refusedConnection.abort()
    await release()
  }
  const refusal = await recoveredRefusal
  assert.equal(refusal.status, 200)
  assert.deepEqual(await refusal.json(), cancelled)
  assert.equal(await sql("SELECT count(*) FROM studio.issued_codes WHERE code='FIX-REJ-NEW'"), '0')
  const originalRefusal = await request(reservePath, { body: refusedRange, key: refusedKey, headers: device })
  assert.equal(originalRefusal.status, 409)
  assert.equal((await originalRefusal.json()).text.key, 'error.dataset.numberRangeTaken')
  await sql(`UPDATE system.idempotency SET created_at_ms=1 WHERE key='${refusedKey}'; SELECT system.expire_idempotency(2)`)
  assert.equal(await sql(`SELECT result_expired FROM system.idempotency WHERE key='${refusedKey}'`), 't')
  const expiredRefusal = await request(reserveRecoveryPath, { body: refusedRange, key: refusedKey, headers: device })
  assert.equal(expiredRefusal.status, 200)
  assert.deepEqual(await expiredRefusal.json(), cancelled)
  assert.equal((await request(reserveRecoveryPath, {
    body: { ...refusedRange, codes: ['FIX-REJ-NEW'] }, key: refusedKey, headers: device,
  })).status, 409)
  console.log('PASS response loss at a rejected range reservation recovers no effect, even after expiry, and remains bound to the original arguments')

  const retirementConnection = new AbortController()
  const recoveredKey = freshStudioKey()
  let retirementReplay
  release = await blockCommit(gate)
  try {
    const rejected = assert.rejects(request('/api/v1/rpc/codes_retire', {
      body: recoveredRetirement, key: recoveredKey, headers: device, signal: retirementConnection.signal,
    }), { name: 'AbortError' })
    rejected.catch(() => {})
    const waiting = `SELECT count(*) FROM pg_stat_activity
      WHERE wait_event='advisory' AND query LIKE 'UPDATE studio.issued_codes%'`
    await eventually(async () => await sql(waiting) === '1', 'Retirement did not pause before commit')
    retirementConnection.abort()
    await rejected
    assert.equal(await sql(waiting), '1')
    assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='FIX-REG-LOST'"), 'active')
    retirementReplay = request('/api/v1/rpc/codes_retire', {
      body: { ...recoveredRetirement, reviewOnly: true }, key: retryKey(recoveredKey), headers: device,
    })
    await eventually(async () => await sql(`SELECT count(*) FROM pg_stat_activity
      WHERE wait_event='advisory' AND query LIKE 'SELECT pg_advisory_xact_lock%' AND state='active'`) === '1',
    'Retirement replay did not wait for the original root')
  } finally {
    retirementConnection.abort()
    await release()
  }
  assert.equal((await retirementReplay).status, 200)
  assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='FIX-REG-LOST'"), 'retired')
  await sql('DROP TRIGGER fixture_pause_receipt ON studio.issued_codes; DROP FUNCTION public.fixture_pause_receipt()')
  console.log('PASS retirement transaction survives client disconnect and its replay waits for the committed result')

  const absentBand = { ...bulkFacts, id: 'fixture-retirement-absence-cycle' }
  const absentRegistration = { ...scopedRegistration, wristbandId: absentBand.id, codes: ['FIX-ABSENT'] }
  const absentReply = await request(registrationPath, { body: absentRegistration, key: randomUUID(), headers: device })
  assert.equal(absentReply.status, 200)
  const [beforeAbsenceCycle] = (await absentReply.json()).rollbackRetirements
  const absentReview = await receiptRequest('codes_retire', { ...beforeAbsenceCycle, reviewOnly: true }, freshStudioKey())
  assert.equal(absentReview.status, 409)
  const absentReviewRef = (await absentReview.json()).text.params.reference.text
  assert.equal(await sql(`SELECT review_scope FROM system.studio_retirements WHERE id='${absentReviewRef}'`), '0:')
  const codeBeforeCycle = await sql("SELECT xmin::text FROM studio.issued_codes WHERE code='FIX-ABSENT'")
  assert.equal((await receiptRequest('studio_wristband_facts', absentBand, freshStudioKey())).status, 200)
  const absenceDelete = await pairedDelete(absentBand.id, bulkProject)
  assert.equal((await receiptRequest('studio_delete_facts', absenceDelete.body, absenceDelete.key)).status, 200)
  assert.equal(await sql(`SELECT count(*) FROM studio.wristbands WHERE id='${absentBand.id}'`), '0')
  assert.equal(await sql(`SELECT count(*) FROM studio.retirement_scope_tombstones WHERE wristband_id='${absentBand.id}'`), '1')
  assert.equal(await sql("SELECT xmin::text FROM studio.issued_codes WHERE code='FIX-ABSENT'"), codeBeforeCycle)
  assert.equal((await request(`/api/v1/operations/studio-retirements/${absentReviewRef}/retire`, {
    body: { projectId: bulkProject, reason: 'Fixture attempts to use a stale absence snapshot' }, headers: device,
  })).status, 409)
  assert.equal((await receiptRequest('codes_retire', beforeAbsenceCycle, freshStudioKey())).status, 409)
  assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='FIX-ABSENT'"), 'active')
  const authorityBand = { ...bulkFacts, id: 'fixture-absence-authority' }
  const authorityRegistration = { ...scopedRegistration, wristbandId: authorityBand.id, codes: ['FIX-ABS-AUTH'] }
  assert.equal((await request(registrationPath, { body: authorityRegistration, key: randomUUID(), headers: device })).status, 200)
  const authorityDelete = await pairedDelete(authorityBand.id, bulkProject)
  assert.equal((await receiptRequest('studio_delete_facts', authorityDelete.body, authorityDelete.key)).status, 200)
  assert.equal(await sql(`SELECT retirement_scope FROM system.studio_retirement_authority WHERE wristband_id='${authorityBand.id}'`), '0:')
  assert.equal((await receiptRequest('studio_wristband_facts', authorityBand, freshStudioKey())).status, 200)
  await sql(`DELETE FROM studio.wristbands WHERE id='${authorityBand.id}'`)
  assert.equal((await receiptRequest('codes_retire', authorityDelete.retirement, freshStudioKey())).status, 409)
  assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='FIX-ABS-AUTH'"), 'active')
  console.log('PASS a wristband absent before and after a create-delete cycle invalidates proof, Owner snapshot and bulk delete authority')

  const resetRegistration = { ...scopedRegistration, wristbandId: 'fixture-paired-after-wipe', codes: ['FIX-PAIR-EPOCH'] }
  assert.equal((await request(registrationPath, { body: resetRegistration, key: randomUUID(), headers: device })).status, 200)
  const delayed = await pairedDelete(resetRegistration.wristbandId, bulkProject)
  // The partial import reset bumps this marker without resetting issued_codes.
  await sql(`INSERT INTO audit.target_generations (target_type,generation) VALUES ('studio.wristbands',1)
    ON CONFLICT (target_type) DO UPDATE SET generation=audit.target_generations.generation+1`)
  const blockedDelete = await receiptRequest('studio_delete_facts', delayed.body, delayed.key)
  assert.equal(blockedDelete.status, 409)
  assert.match((await blockedDelete.json()).text.params.reference.text, /^[a-f0-9-]{36}$/)
  assert.equal(await sql(`SELECT count(*) FROM system.studio_retirement_authority WHERE wristband_id='${resetRegistration.wristbandId}'`), '0')
  assert.equal((await receiptRequest('codes_retire', delayed.retirement, freshStudioKey())).status, 409)
  assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='FIX-PAIR-EPOCH'"), 'active')
  const unpublished = { wristbandId: 'fixture-empty-delete-pair', sourceProjectId: bulkProject }
  const emptyDeleteKey = freshStudioKey()
  assert.equal((await receiptRequest('studio_delete_facts', unpublished, emptyDeleteKey)).status, 200)
  assert.equal(await sql(`SELECT generations::text FROM system.studio_retirement_authority WHERE wristband_id='${unpublished.wristbandId}'`), '{}')
  const emptyBulk = { ...unpublished, deleteRoot: emptyDeleteKey.slice(3, -2), codes: null }
  assert.equal((await receiptRequest('codes_retire', emptyBulk, freshStudioKey())).status, 200)
  assert.equal((await receiptRequest('codes_register', {
    wristbandId: unpublished.wristbandId, projectId: bulkProject, source: 'manual', codes: ['FIX-PAIR-LATE'],
  })).status, 200)
  assert.equal((await receiptRequest('codes_retire', emptyBulk, freshStudioKey())).status, 409)
  assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='FIX-PAIR-LATE'"), 'active')
  console.log('PASS a delete queued before reset cannot issue a new receipt for its delayed bulk retirement')

  if (process.env.F01_08_STUDIO_TEST_BINARY) {
    const startupProject = '55000000-0000-4000-8000-000000000001'
    const startupBand = '55000000-0000-4000-8000-000000000002'
    assert.equal((await receiptRequest('studio_project_facts', { ...facts, id: startupProject }, freshStudioKey())).status, 200)
    const studioRuntime = join(scratch, 'studio-registration-runtime')
    await mkdir(studioRuntime)
    const studioTest = resolve(process.env.F01_08_STUDIO_TEST_BINARY)
    const studioArgs = ['--exact', 'sync::registrations::tests::registration_core_loopback_child']
    const runtimeEnv = {
      ...baseEnv, KEMXTRI_TEST_REGISTRATION_RUNTIME: studioRuntime,
      KEMXTRI_TEST_REGISTRATION_ORIGIN: origin, KEMXTRI_TEST_REGISTRATION_TOKEN: token,
      KEMXTRI_TEST_REGISTRATION_DEVICE: device['x-device-id'],
    }
    await assert.rejects(run(studioTest, studioArgs, { env: runtimeEnv, timeout: 30_000 }), { code: 73 })
    assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='FIX-PROCESS'"), 'active')
    assert.equal(await sql(`SELECT count(*) FROM studio.wristbands WHERE id='${startupBand}'`), '0')
    const main = new DatabaseSync(join(studioRuntime, 'studio.sqlite'))
    const journal = new DatabaseSync(join(studioRuntime, 'registration-journal.sqlite'))
    try {
      assert.equal(main.prepare("SELECT count(*) n FROM dataset_issued_codes WHERE code='FIX-PROCESS'").get().n, 0)
      assert.equal(main.prepare("SELECT count(*) n FROM sync_outbox WHERE kind='wristbandFacts'").get().n, 1)
      assert.equal(main.prepare("SELECT count(*) n FROM sync_outbox WHERE kind='registrationRecovery'").get().n, 0)
      const attempt = journal.prepare("SELECT key,body FROM attempts").get()
      assert.deepEqual(JSON.parse(attempt.body).request.codes, ['FIX-PROCESS'])
      assert.match(attempt.key, /^[0-9a-f-]{36}$/)
      assert.equal(await sql(`SELECT status FROM system.idempotency WHERE key='${attempt.key}'`), '200')
      for (let pass = 0; pass < 2; pass++) {
        const result = await run(studioTest, studioArgs, {
          env: { ...runtimeEnv, KEMXTRI_TEST_REGISTRATION_RECOVER: '1' }, timeout: 30_000,
        })
        assert.match(result.stdout, /1 passed/)
      }
      assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='FIX-PROCESS'"), 'retired')
      assert.equal(await sql(`SELECT count(*) FROM studio.wristbands WHERE id='${startupBand}'`), '1')
      assert.equal(await sql(`SELECT
        (SELECT min(id) FROM audit.audit_logs WHERE target_type='studio.issued_codes' AND action='update'
            AND target_ref->>'audit_ref'=(SELECT audit_ref::text FROM studio.issued_codes WHERE code='FIX-PROCESS'))
        <
        (SELECT min(id) FROM audit.audit_logs WHERE target_type='studio.wristbands'
            AND action='insert' AND target_ref->>'id'='${startupBand}')`), 't')
      assert.equal(await sql(`SELECT count(*) FROM system.idempotency WHERE key='${attempt.key}'`), '1')
      assert.equal(main.prepare("SELECT count(*) n FROM sync_outbox").get().n, 0)
      assert.equal(journal.prepare("SELECT count(*) n FROM attempts").get().n, 0)

      const carried = { wristbandId: startupBand, material: 'fixture-unstocked', sheets: 1,
        reference: 'Fixture v7 ACK lost before Studio recorded attempts', runKey: randomUUID(), printedAtMs: Date.now() }
      assert.deepEqual(await (await receiptRequest('production_event', carried)).json(), { held: false })
      assert.notEqual(await sql(`SELECT state FROM studio.production_runs WHERE run_key='${carried.runKey}'`), 'returned')
      const carriedRoot = studioOperationKey(Date.now()).slice(3, -2)
      main.prepare(`INSERT INTO sync_outbox (key,kind,scope,body,created_at_ms)
        VALUES (?,'productionEvent',?,?,0)`).run(carriedRoot, carried.wristbandId, JSON.stringify(carried))
      main.prepare('INSERT INTO sync_pending_takes VALUES (?,?,0)').run(carried.runKey, carried.wristbandId)
      const restarted = await run(studioTest, studioArgs, {
        env: { ...runtimeEnv, KEMXTRI_TEST_REGISTRATION_RECOVER: '1' }, timeout: 30_000,
      })
      assert.match(restarted.stdout, /1 passed/)
      assert.equal(await sql(`SELECT state FROM studio.production_runs WHERE run_key='${carried.runKey}'`), 'returned')
      assert.equal(await sql(`SELECT count(*) FROM system.idempotency WHERE key LIKE 'ob-${carriedRoot}-%'`), '0')
      assert.equal(main.prepare('SELECT count(*) n FROM sync_outbox WHERE key=?').get(carriedRoot).n, 0)
      console.log('PASS startup returns a committed v7 production report with no local attempt marker without resending it')
    } finally {
      journal.close()
      main.close()
    }
    console.log('PASS Studio startup recovers registration before previously queued facts create the wristband')

    const paper = { ...item('F0108-PUBLISHED'), uom: 'sheet' }
    const paperResponse = await request(addItem, { body: paper, key: randomUUID() })
    assert.equal(paperResponse.status, 201)
    const { id: paperId } = await paperResponse.json()
    assert.equal((await rpc('record_inventory_stock_movement', {
      id: paperId, input: { ...stock.input, quantity: 5, reference: 'F0108-PUBLISHED' },
    })).status, 200)
    const publishedRun = { wristbandId: startupBand, material: paper.name, sheets: 1,
      reference: 'Fixture published PDF', runKey: randomUUID(), printedAtMs: Date.now() }
    assert.deepEqual(await (await receiptRequest('production_event', publishedRun)).json(), { held: false })
    assert.equal(await sql(`SELECT state FROM studio.production_runs WHERE run_key='${publishedRun.runKey}' AND item_id='${paperId}'`), 'taken')
    const beforeRestart = await sql(`SELECT count(*) FROM inventory.stock_movements WHERE item_id='${paperId}'`)
    assert.equal(beforeRestart, '2')
    const outputRoot = join(scratch, 'studio-published-output')
    await mkdir(outputRoot)
    const outputTest = ['--exact', 'workflows::generate::publication_tests::publication_crash_child']
    await assert.rejects(run(studioTest, outputTest, {
      env: { ...baseEnv, KEMXTRI_TEST_OUTPUT_CRASH: outputRoot,
        KEMXTRI_TEST_OUTPUT_PUBLISHED: '1', KEMXTRI_TEST_OUTPUT_RUN_KEY: publishedRun.runKey }, timeout: 30_000,
    }), { code: 73 })
    assert.match(await readFile(join(outputRoot, 'fixture.pdf'), 'utf8'), /^%PDF/)
    const publicationRestart = await run(studioTest, studioArgs, {
      env: { ...runtimeEnv, KEMXTRI_TEST_REGISTRATION_RUNTIME: outputRoot,
        KEMXTRI_TEST_REGISTRATION_RECOVER: '1' }, timeout: 30_000,
    })
    assert.match(publicationRestart.stdout, /1 passed/)
    assert.equal(await sql(`SELECT state FROM studio.production_runs WHERE run_key='${publishedRun.runKey}'`), 'taken')
    assert.equal(await sql(`SELECT count(*) FROM inventory.stock_movements WHERE item_id='${paperId}'`), beforeRestart)
    const settled = new DatabaseSync(join(outputRoot, 'studio.sqlite'))
    try {
      assert.equal(settled.prepare('SELECT count(*) n FROM sync_pending_takes').get().n, 0)
    } finally {
      settled.close()
    }
    console.log('PASS Studio restart after PDF publication keeps the original PostgreSQL stock charge')
  }

  const staffProject = 'fixture-staff-review-project'
  const staffBand = { ...bulkFacts, id: 'fixture-staff-review-band', projectId: staffProject }
  assert.equal((await receiptRequest('studio_project_facts', { ...facts, id: staffProject }, freshStudioKey())).status, 200)
  assert.equal((await receiptRequest('studio_wristband_facts', staffBand, freshStudioKey())).status, 200)
  assert.equal((await receiptRequest('codes_register', {
    wristbandId: staffBand.id, projectId: staffProject, source: 'manual', codes: ['FIX-STAFF'],
  })).status, 200)
  const staffToken = randomBytes(32).toString('base64url')
  const staffDevice = { 'x-device-id': randomUUID() }
  const staffDigest = createHash('sha256').update(staffToken).digest('hex')
  await sql(`INSERT INTO accounts.users (id,email,name,verified,kind,role)
    VALUES ('fixture-review-staff','fixture-review-staff@example.invalid','Fixture Staff',true,'internal','staff');
    INSERT INTO accounts.sessions VALUES ('${staffDigest}','fixture-review-staff',clock_timestamp()+interval '1 hour');
    INSERT INTO studio.locks (project_id,user_id,device_id,device_name,since_ms)
    VALUES ('${staffProject}','fixture-review-staff','${staffDevice['x-device-id']}','Fixture Staff PC',0)`)
  const staffCall = (path, body, key) => request(path, { body, key, authorization: staffToken, headers: staffDevice })
  const legacyRetirementPath = '/api/v1/studio/legacy-retirement/codes_retire'
  const legacyRetirementBody = { wristbandId: staffBand.id, codes: null, reviewOnly: true }
  const legacyRetirementKey = studioOperationKey(Date.now())
  const staffReview = await staffCall(legacyRetirementPath, legacyRetirementBody, legacyRetirementKey)
  assert.equal(staffReview.status, 409)
  const staffReference = (await staffReview.json()).text.params.reference.text
  const staffOps = `/api/v1/operations/studio-retirements/${staffReference}`
  const ownerReason = { reason: 'Fixture resolves a review without taking the staff checkout' }
  assert.equal((await staffCall(`${staffOps}/dismiss`, ownerReason)).status, 403)
  assert.equal((await request(`${staffOps}/dismiss`, { body: ownerReason, headers: device })).status, 204)
  assert.equal((await staffCall(legacyRetirementPath, legacyRetirementBody, retryKey(legacyRetirementKey))).status, 200)
  assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='FIX-STAFF'"), 'active')
  const retirementResolvedByOwner = { wristbandId: staffBand.id, codes: ['FIX-STAFF'], reviewOnly: true }
  const staffRetireKey = freshStudioKey()
  const staffRetireReview = await staffCall('/api/v1/rpc/codes_retire', retirementResolvedByOwner, staffRetireKey)
  assert.equal(staffRetireReview.status, 409)
  const staffRetireReference = (await staffRetireReview.json()).text.params.reference.text
  const retireStaff = `/api/v1/operations/studio-retirements/${staffRetireReference}/retire`
  assert.equal((await request(retireStaff, { body: { ...ownerReason, projectId: bulkProject }, headers: device })).status, 409)
  assert.equal((await staffCall(retireStaff, { ...ownerReason, projectId: staffProject })).status, 403)
  assert.equal((await request(retireStaff, { body: { ...ownerReason, projectId: staffProject }, headers: device })).status, 204)
  assert.equal((await staffCall('/api/v1/rpc/codes_retire', retirementResolvedByOwner, retryKey(staffRetireKey))).status, 200)
  assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='FIX-STAFF'"), 'retired')
  assert.equal(await sql(`SELECT user_id FROM studio.locks WHERE project_id='${staffProject}'`), 'fixture-review-staff')
  const legacyAckKey = studioOperationKey(Date.now())
  await sql(`INSERT INTO system.idempotency (user_id,key,command,status,body,created_at_ms)
    VALUES ('fixture-review-staff','${legacyAckKey}','codes_retire',200,'null',${Date.now()})`)
  const legacyAck = await staffCall(legacyRetirementPath, legacyRetirementBody, legacyAckKey)
  assert.equal(legacyAck.status, 409)
  const legacyAckRef = (await legacyAck.json()).text.params.reference.text
  assert.equal((await request(`/api/v1/operations/studio-legacy-replays/${legacyAckRef}/acknowledge`, {
    body: { ...ownerReason, projectId: staffProject }, headers: device,
  })).status, 204)
  assert.equal((await staffCall(legacyRetirementPath, legacyRetirementBody, retryKey(legacyAckKey))).status, 200)
  assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='FIX-STAFF'"), 'retired')
  console.log('PASS Owner resolves review-only legacy and current retirements while the authorized staff device retains checkout')

  assert.equal((await request('/api/v1/rpc/studio_wristband_facts', { body: bulkFacts, headers: device })).status, 200)
  await sql("INSERT INTO studio.issued_codes (code,wristband_id,project_id,source,status,issued_at_ms) VALUES ('F8-OLD','fixture-bulk-band','fixture-bulk-project','manual','active',0)")
  for (const key of [undefined, randomUUID(), freshStudioKey()]) {
    assert.equal((await request('/api/v1/rpc/codes_retire', {
      body: { wristbandId: bulkFacts.id, codes: null }, key, headers: device,
    })).status, 409)
  }
  assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='F8-OLD'"), 'active')
  const deletePath = '/api/v1/rpc/studio_delete_facts'
  const neverPublished = { wristbandId: 'fixture-registered-before-facts', projectId: bulkProject,
    source: 'manual', codes: ['F8-EARLY-REGISTRATION'] }
  assert.equal((await request('/api/v1/rpc/codes_register', { body: neverPublished, headers: device })).status, 200)
  assert.equal(await sql(`SELECT count(*) FROM studio.wristbands WHERE id='${neverPublished.wristbandId}'`), '0')
  const earlyDelete = await pairedDelete(neverPublished.wristbandId, bulkProject)
  assert.equal(await (await request(deletePath, { body: earlyDelete.body, key: earlyDelete.key, headers: device })).json(), null)
  assert.equal(await (await request('/api/v1/rpc/codes_retire', {
    body: earlyDelete.retirement, key: freshStudioKey(), headers: device,
  })).json(), null)
  assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='F8-EARLY-REGISTRATION'"), 'retired')
  const laterCode = { ...neverPublished, wristbandId: 'fixture-later-generation', codes: ['F8-EARLY-A'] }
  assert.equal((await request('/api/v1/rpc/codes_register', { body: laterCode, headers: device })).status, 200)
  const laterDelete = await pairedDelete(laterCode.wristbandId, bulkProject)
  assert.equal(await (await request(deletePath, { body: laterDelete.body, key: laterDelete.key, headers: device })).json(), null)
  assert.equal((await request('/api/v1/rpc/codes_register', {
    body: { ...laterCode, codes: ['F8-LATE-B'] }, headers: device,
  })).status, 200)
  const generationReview = await request('/api/v1/rpc/codes_retire', {
    body: laterDelete.retirement, key: freshStudioKey(), headers: device,
  })
  assert.equal(generationReview.status, 409)
  assert.match((await generationReview.json()).text.params.reference.text, /^[a-f0-9-]{36}$/)
  assert.equal(await sql("SELECT count(*) FROM studio.issued_codes WHERE code IN ('F8-EARLY-A','F8-LATE-B') AND status='active'"), '2')
  console.log('PASS delete acknowledges registry-first wristbands with a generation fence and reviews a later registration')
  const { key: deleteKey, body: deleteBody, retirement: bulkRetire } = await pairedDelete(bulkFacts.id, bulkProject)
  assert.equal((await request(deletePath, { body: deleteBody, key: deleteKey, headers: device })).status, 200)
  assert.equal(await sql(`SELECT replay_projects::text FROM system.idempotency WHERE key='${deleteKey}'`), `{${bulkProject}}`)
  assert.equal((await receiptRequest('codes_retire', { ...bulkRetire, deleteRoot: laterDelete.retirement.deleteRoot }, freshStudioKey())).status, 409)
  assert.equal((await receiptRequest('codes_retire', { ...bulkRetire, sourceProjectId: alternateProject }, freshStudioKey())).status, 409)
  assert.equal((await receiptRequest('codes_retire', { wristbandId: bulkFacts.id, codes: null })).status, 409)
  assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='F8-OLD'"), 'active')
  const bulkKey = freshStudioKey()
  const all = await request('/api/v1/rpc/codes_retire', { body: bulkRetire, key: bulkKey, headers: device })
  assert.equal(all.status, 200)
  assert.equal(await all.json(), null)
  assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='F8-OLD'"), 'retired')
  await sql(`INSERT INTO studio.locks (project_id,user_id,device_id,device_name,since_ms)
             SELECT '${bulkProject}',id,'${otherDevice}','Fixture Other PC',0 FROM accounts.users WHERE email='${email}'`)
  assert.equal((await request(deletePath, { body: deleteBody, key: deleteKey, headers: device })).status, 409)
  await sql(`UPDATE studio.locks SET device_id='${device['x-device-id']}' WHERE project_id='${bulkProject}'`)
  assert.equal(await (await request(deletePath, { body: deleteBody, key: deleteKey, headers: device })).json(), null)
  console.log('PASS bulk retirement requires the original delete receipt and project, including replay after checkout changes')

  const oldFacts = { ...facts, id: 'f0108-legacy-facts' }
  const oldFactsBand = { ...bulkFacts, id: 'f0108-legacy-facts-band', projectId: oldFacts.id }
  const oldFactsKey = studioOperationKey(Date.now())
  const oldFactsBandKey = studioOperationKey(Date.now())
  const bandFactsPath = '/api/v1/rpc/studio_wristband_facts'
  const unlockedProject = { ...facts, id: 'f0108-bundle-replay' }
  const unlockedBand = { ...bulkFacts, id: 'f0108-bundle-band', projectId: unlockedProject.id }
  const unlockedFacts = freshStudioKey()
  const unlockedBandKey = freshStudioKey()
  assert.equal((await request(factsPath, { body: unlockedProject, key: unlockedFacts, headers: device, legacyRoute: true })).status, 422)
  assert.equal((await request('/api/v1/studio/outbox/studio_project_facts', {
    body: unlockedProject, key: studioOperationKey(Date.now()), headers: device,
  })).status, 422)
  assert.equal((await request(factsPath, { body: unlockedProject, key: unlockedFacts, headers: device })).status, 200)
  assert.equal((await request(bandFactsPath, { body: unlockedBand, key: unlockedBandKey, headers: device })).status, 200)
  const registered = { wristbandId: unlockedBand.id, projectId: unlockedProject.id, source: 'manual', codes: ['F8-HOLDER'] }
  assert.equal((await request('/api/v1/rpc/codes_register', { body: registered, headers: device })).status, 200)
  const blob = 'Synthetic Studio check-in'
  const sha256 = createHash('sha256').update(blob).digest('hex')
  const query = new URLSearchParams({ baseVersion: '0', release: 'true', sha256, name: 'Fixture bundle' })
  await eventually(async () => await sql("SELECT count(*) FROM system.jobs WHERE consumer='core.inventory_refresh' AND state IN ('pending', 'leased')") === '0',
    'Earlier RPC refreshes did not drain before bundle fixture')
  await stop(worker)
  for (let retry = 0; retry < 2; retry++) {
    const upload = await fetch(`${origin}/api/v1/studio/bundles/${unlockedProject.id}?${query}`, {
      method: 'PUT', headers: { ...device, authorization: `Bearer ${token}` }, body: blob, signal: AbortSignal.timeout(10000),
    })
    assert.equal(upload.status, 200)
    assert.deepEqual(await upload.json(), { version: 1 })
  }
  assert.equal(await sql("SELECT count(*) FROM system.jobs j JOIN system.outbox_events e ON e.id=j.outbox_id WHERE e.aggregate_id='studio_check_in' AND j.state='pending'"), '1')
  assert.equal(await (await request(factsPath, { body: unlockedProject, key: unlockedFacts, headers: device })).json(), null)
  assert.equal(await (await request(bandFactsPath, { body: unlockedBand, key: unlockedBandKey, headers: device })).json(), null)
  const holderKey = randomUUID()
  const retireAfterCheckout = () => request('/api/v1/rpc/codes_retire', {
    body: { wristbandId: unlockedBand.id, codes: registered.codes }, key: holderKey, headers: device,
  })
  assert.equal((await retireAfterCheckout()).status, 503)
  assert.equal(await sql(`SELECT count(*) FROM system.idempotency WHERE key='${holderKey}'`), '0')
  assert.equal((await request('/api/v1/rpc/studio_checkout', {
    body: { projectId: unlockedProject.id, deviceName: 'Fixture PC' }, headers: device,
  })).status, 200)
  assert.equal(await (await retireAfterCheckout()).json(), null)
  worker = start(workerPath, 'Worker dispatching committed bundle')
  await eventually(async () => await sql("SELECT count(*) FROM system.jobs j JOIN system.outbox_events e ON e.id=j.outbox_id WHERE e.aggregate_id='studio_check_in' AND j.state='succeeded'") === '1',
    'Bundle refresh did not settle')
  console.log('PASS bundle check-in queues one refresh and release preserves facts replay and transient holder recovery')

  const alternativeFacts = { ...oldFacts, id: 'f0108-legacy-alternative' }
  const swappedKey = studioOperationKey(Date.now())
  assert.equal((await request(factsPath, { body: oldFacts, headers: device })).status, 200)
  assert.equal((await request(bandFactsPath, { body: oldFactsBand, headers: device })).status, 200)
  await sql(`INSERT INTO system.idempotency (user_id,key,command,status,body,created_at_ms)
    SELECT u.id, f.key, f.command, 200, 'null', floor(extract(epoch FROM clock_timestamp())*1000)::bigint FROM accounts.users u
    CROSS JOIN (VALUES ('${oldFactsKey}', 'studio_project_facts'), ('${oldFactsBandKey}', 'studio_wristband_facts'),
      ('${swappedKey}', 'studio_project_facts')) AS f(key, command) WHERE u.email='${email}';
    INSERT INTO studio.locks (project_id,user_id,device_id,device_name,since_ms)
    SELECT '${oldFacts.id}',id,'${otherDevice}','Fixture Other PC',0 FROM accounts.users WHERE email='${email}'`)
  assert.equal((await request(factsPath, { body: oldFacts, headers: device, key: oldFactsKey })).status, 409)
  await sql(`UPDATE studio.locks SET device_id='${device['x-device-id']}' WHERE project_id='${oldFacts.id}'`)
  assert.equal((await request(factsPath, { body: alternativeFacts, headers: device })).status, 200)
  assert.equal(await sql(`SELECT (SELECT changed_at_ms FROM studio.projects WHERE id='${alternativeFacts.id}')
    - (SELECT created_at_ms FROM system.idempotency WHERE key='${swappedKey}') < 25000`), 't')
  assert.equal((await request(factsPath, { body: alternativeFacts, headers: device, key: retryKey(swappedKey) })).status, 409)
  assert.equal(await sql(`SELECT request_fingerprint IS NULL FROM system.idempotency WHERE key='${swappedKey}'`), 't')
  for (const [path, body, key] of [[factsPath, oldFacts, oldFactsKey], [bandFactsPath, oldFactsBand, oldFactsBandKey]]) {
    const retry = (suffix) => request(path, { body, headers: device, key: retryKey(key, suffix) })
    const pending = await retry(1)
    assert.equal(pending.status, 409)
    const review = (await pending.json()).text.params.reference.text
    assert.equal((await (await retry(2)).json()).text.params.reference.text, review)
    assert.equal((await request(`/api/v1/operations/studio-legacy-replays/${review}/acknowledge`, {
      body: { projectId: alternativeFacts.id, reason: 'Fixture checks the wrong scope' }, headers: device,
    })).status, 409)
    assert.equal((await request(`/api/v1/operations/studio-legacy-replays/${review}/acknowledge`, {
      body: { projectId: oldFacts.id, reason: 'Fixture confirms original Studio request' }, headers: device,
    })).status, 204)
    assert.equal(await (await retry(3)).json(), null)
    await sql(`UPDATE studio.locks SET device_id='${otherDevice}' WHERE project_id='${oldFacts.id}'`)
    assert.equal((await retry(4)).status, 409)
    await sql(`UPDATE studio.locks SET device_id='${device['x-device-id']}' WHERE project_id='${oldFacts.id}'`)
  }
  assert.equal((await request(bandFactsPath, {
    body: { ...oldFactsBand, quantity: 2 }, headers: device, key: retryKey(oldFactsBandKey, 4),
  })).status, 409)
  assert.equal(await sql(`SELECT count(*) FROM audit.audit_logs WHERE action='update'
    AND target_ref->>'id' IN ('${oldFacts.id}', '${oldFactsBand.id}')`), '0')
  const oldFactsChild = await pairedDelete(oldFactsBand.id, oldFacts.id)
  const oldFactsParent = await pairedProjectDelete(oldFacts.id, [oldFactsChild])
  assert.equal((await receiptRequest('studio_delete_facts', oldFactsChild.body, oldFactsChild.key)).status, 200)
  const lateEmptyChild = freshStudioKey()
  assert.equal((await receiptRequest('studio_delete_facts', {
    wristbandId: oldFactsBand.id, sourceProjectId: oldFacts.id,
  }, lateEmptyChild)).status, 200)
  assert.equal(await sql(`SELECT count(*) FROM system.studio_retirement_authority WHERE wristband_id='${oldFactsBand.id}'
    AND delete_root::text IN ('${oldFactsChild.key.slice(3, -2)}', '${lateEmptyChild.slice(3, -2)}')`), '2')
  assert.equal((await receiptRequest('studio_delete_facts', oldFactsParent.body, oldFactsParent.key)).status, 200)
  assert.equal(await sql(`SELECT count(*) FROM studio.projects WHERE id='${oldFacts.id}'`), '0')
  console.log('PASS a late empty wristband delete cannot replace the original child receipt for its parent')
  const waitingFacts = { ...oldFactsBand, id: 'f0108-legacy-delayed-band', projectId: 'f0108-delayed-project' }
  const delayedKey = studioOperationKey(Date.now())
  const rejectedKey = freshStudioKey()
  assert.equal((await request(bandFactsPath, { body: waitingFacts, headers: device, key: rejectedKey })).status, 404)
  await sql(`UPDATE system.idempotency SET key='${delayedKey}' WHERE key='${rejectedKey}'`)
  assert.equal((await request(factsPath, { body: { ...facts, id: waitingFacts.projectId }, headers: device })).status, 200)
  assert.equal((await request(bandFactsPath, {
    body: { ...waitingFacts, quantity: 2 }, headers: device, key: retryKey(delayedKey),
  })).status, 409)
  assert.equal((await rpc('add_inventory_item', { input: item('F0108-ALIASED-DOMAIN-ERROR') }, retryKey(delayedKey))).status, 409)
  assert.equal(await (await request(bandFactsPath, { body: waitingFacts, headers: device, key: retryKey(delayedKey) })).json(), null)
  console.log('PASS matching projects cannot substitute for the original legacy facts and explicit recovery remains bound across suffixes')

  const applyReview = (id, project, payload, signal) => request(`/api/v1/operations/studio-legacy-replays/${id}/apply`, {
    headers: device, signal, body: { projectId: project, reason: 'Fixture operator verifies an unsent Studio edit', request: payload },
  })
  const freshLegacy = { ...facts, id: 'f0108-v7-owner-applied', name: 'Legacy new project' }
  const freshLegacyKey = studioOperationKey(Date.now())
  const waitReview = await request(factsPath, { body: freshLegacy, headers: device, key: freshLegacyKey })
  assert.equal(waitReview.status, 409)
  const applyRef = (await waitReview.json()).text.params.reference.text
  assert.equal((await applyReview(applyRef, freshLegacy.id, { ...freshLegacy, name: 'Different intent' })).status, 409)
  assert.equal((await applyReview(applyRef, freshLegacy.id, freshLegacy)).status, 204)
  assert.equal((await applyReview(applyRef, freshLegacy.id, freshLegacy)).status, 409)
  assert.equal(await (await request(factsPath, { body: freshLegacy, headers: device, key: retryKey(freshLegacyKey) })).json(), null)
  assert.equal(await sql(`SELECT count(*) FROM system.outbox_events WHERE request_key='${freshLegacyKey}'`), '1')
  const legacyDeleteBody = { projectId: freshLegacy.id }
  const legacyDeleteKey = studioOperationKey(Date.now())
  const pendingDeleteReview = await request(deletePath, { body: legacyDeleteBody, headers: device, key: legacyDeleteKey })
  assert.equal(pendingDeleteReview.status, 409)
  const deleteReviewRef = (await pendingDeleteReview.json()).text.params.reference.text
  assert.equal((await request(`/api/v1/operations/studio-legacy-replays/${deleteReviewRef}/acknowledge`, {
    body: { projectId: alternativeFacts.id, reason: 'Fixture tests explicit delete scope' }, headers: device,
  })).status, 409)
  assert.equal((await applyReview(deleteReviewRef, freshLegacy.id, legacyDeleteBody)).status, 204)
  assert.equal(await (await request(deletePath, { body: legacyDeleteBody, headers: device, key: retryKey(legacyDeleteKey) })).json(), null)
  assert.equal(await sql(`SELECT count(*) FROM audit.audit_logs WHERE action='delete' AND target_type='studio.projects'
    AND target_ref->>'id'='${freshLegacy.id}'`), '1')
  const conflictFacts = { ...facts, id: 'f0108-v7-superseded-review' }
  const staleEdit = await request(factsPath, { body: conflictFacts, headers: device, key: studioOperationKey(Date.now()) })
  assert.equal(staleEdit.status, 409)
  const staleEditId = (await staleEdit.json()).text.params.reference.text
  assert.equal((await request(factsPath, { body: { ...conflictFacts, name: 'Current generation' }, headers: device, key: freshStudioKey() })).status, 200)
  assert.equal((await applyReview(staleEditId, conflictFacts.id, conflictFacts)).status, 409)
  assert.equal(await sql(`SELECT name FROM studio.projects WHERE id='${conflictFacts.id}'`), 'Current generation')
  const absentProject = { ...facts, id: 'f0108-v7-project-aba' }
  const projectABAReview = await request(factsPath, { body: absentProject, headers: device, key: studioOperationKey(Date.now()) })
  assert.equal(projectABAReview.status, 409)
  const projectABARef = (await projectABAReview.json()).text.params.reference.text
  assert.equal((await receiptRequest('studio_project_facts', absentProject, freshStudioKey())).status, 200)
  const projectABADelete = await pairedProjectDelete(absentProject.id, [])
  assert.equal((await receiptRequest('studio_delete_facts', projectABADelete.body, projectABADelete.key)).status, 200)
  assert.equal(await sql(`SELECT count(*) FROM studio.project_scope_tombstones WHERE project_id='${absentProject.id}'`), '1')
  assert.equal((await applyReview(projectABARef, absentProject.id, absentProject)).status, 409)
  assert.equal(await sql(`SELECT count(*) FROM studio.projects WHERE id='${absentProject.id}'`), '0')

  const abaBand = { ...bulkFacts, id: 'f0108-v7-band-aba', projectId: conflictFacts.id }
  const bandABAReview = await request(bandFactsPath, { body: abaBand, headers: device, key: studioOperationKey(Date.now()) })
  assert.equal(bandABAReview.status, 409)
  const bandABARef = (await bandABAReview.json()).text.params.reference.text
  assert.equal((await receiptRequest('studio_wristband_facts', abaBand, freshStudioKey())).status, 200)
  const bandABADelete = await pairedDelete(abaBand.id, conflictFacts.id)
  assert.equal((await receiptRequest('studio_delete_facts', bandABADelete.body, bandABADelete.key)).status, 200)
  assert.equal(await sql(`SELECT count(*) FROM studio.retirement_scope_tombstones WHERE wristband_id='${abaBand.id}'`), '1')
  assert.equal((await applyReview(bandABARef, conflictFacts.id, abaBand)).status, 409)
  assert.equal(await sql(`SELECT count(*) FROM studio.wristbands WHERE id='${abaBand.id}'`), '0')
  console.log('PASS project and wristband tombstones prevent old reviews from resurrecting deleted facts')

  const staffDeleteProject = { ...facts, id: 'f0108-v7-staff-delete-project' }
  assert.equal((await receiptRequest('studio_project_facts', staffDeleteProject, freshStudioKey())).status, 200)
  await sql(`INSERT INTO studio.bundles (project_id,version,sha256,size,created_by,created_at_ms)
    VALUES ('${staffDeleteProject.id}',1,repeat('b',64),1,'fixture-review-staff',0);
    INSERT INTO studio.locks (project_id,user_id,device_id,since_ms,base_version)
    VALUES ('${staffDeleteProject.id}','fixture-review-staff','${staffDevice['x-device-id']}',0,1);`)
  const staffDeleteBody = { projectId: staffDeleteProject.id }
  const wrongStaffKey = studioOperationKey(Date.now())
  const wrongStaff = await request(deletePath, { body: staffDeleteBody, key: wrongStaffKey,
    authorization: staffToken, headers: { 'x-device-id': otherDevice } })
  assert.equal(wrongStaff.status, 409)
  assert.equal((await applyReview((await wrongStaff.json()).text.params.reference.text, staffDeleteProject.id, staffDeleteBody)).status, 409)
  const staffDeleteKey = studioOperationKey(Date.now())
  const staffDelete = await staffCall(deletePath, staffDeleteBody, staffDeleteKey)
  assert.equal(staffDelete.status, 409)
  const staffDeleteRef = (await staffDelete.json()).text.params.reference.text
  assert.equal(await sql(`SELECT origin_device_id FROM system.studio_legacy_replays WHERE id='${staffDeleteRef}'`), staffDevice['x-device-id'])
  assert.equal((await staffCall(`/api/v1/operations/studio-legacy-replays/${staffDeleteRef}/apply`, {
    projectId: staffDeleteProject.id, reason: 'Fixture verifies role boundary', request: staffDeleteBody,
  })).status, 403)
  await sql("UPDATE accounts.users SET disabled=true WHERE id='fixture-review-staff'")
  assert.equal((await applyReview(staffDeleteRef, staffDeleteProject.id, staffDeleteBody)).status, 409)
  await sql("UPDATE accounts.users SET disabled=false WHERE id='fixture-review-staff'")
  assert.equal(await sql(`SELECT user_id FROM studio.locks WHERE project_id='${staffDeleteProject.id}'`), 'fixture-review-staff')
  assert.equal((await applyReview(staffDeleteRef, staffDeleteProject.id, staffDeleteBody)).status, 204)
  assert.equal(await (await staffCall(deletePath, staffDeleteBody, retryKey(staffDeleteKey))).json(), null)
  assert.equal(await sql(`SELECT count(*) FROM studio.locks WHERE project_id='${staffDeleteProject.id}'`), '0')
  assert.equal(await sql(`SELECT count(*) FROM studio.bundles WHERE project_id='${staffDeleteProject.id}'`), '0')
  assert.equal(await sql(`SELECT count(*) FROM audit.audit_logs WHERE action='delete' AND target_type='studio.projects'
    AND target_ref->>'id'='${staffDeleteProject.id}' AND actor_id=(SELECT id FROM accounts.users WHERE email='${email}')`), '1')
  console.log('PASS Owner applies a v7 delete using the enabled original staff checkout and records the Owner decision')
  const releasedProject = { ...facts, id: 'f0108-v7-review-after-release' }
  const releasedBand = { ...bulkFacts, id: 'f0108-v7-reviewed-wristband', projectId: releasedProject.id }
  assert.equal((await receiptRequest('studio_project_facts', releasedProject, freshStudioKey())).status, 200)
  assert.equal((await receiptRequest('studio_wristband_facts', releasedBand, freshStudioKey())).status, 200)
  await sql(`INSERT INTO studio.bundles (project_id,version,sha256,size,created_by,created_at_ms)
    VALUES ('${releasedProject.id}',1,repeat('c',64),1,'fixture-review-staff',0);
    INSERT INTO studio.locks (project_id,user_id,device_id,since_ms,base_version)
    VALUES ('${releasedProject.id}','fixture-review-staff','${staffDevice['x-device-id']}',0,1);`)
  const releasedDelete = { wristbandId: releasedBand.id }
  const releasedReview = await staffCall(deletePath, releasedDelete, studioOperationKey(Date.now()))
  assert.equal(releasedReview.status, 409)
  const releasedRef = (await releasedReview.json()).text.params.reference.text
  const delayedV4Key = freshStudioKey()
  const v4ReleasedDelete = { ...releasedDelete, sourceProjectId: releasedProject.id }
  const delayedProof = await staffCall('/api/v1/studio/wristband-delete-proof', {
    ...v4ReleasedDelete, deleteRoot: delayedV4Key.slice(3, -2),
  })
  assert.equal(delayedProof.status, 200)
  const { generationProof: releasedProof } = await delayedProof.json()
  assert.match(releasedProof, /^[a-f0-9]{64}$/)
  assert.equal((await staffCall('/api/v1/rpc/studio_release', { projectId: releasedProject.id })).status, 200)
  assert.equal((await applyReview(releasedRef, releasedProject.id, releasedDelete)).status, 409)
  assert.equal((await staffCall(deletePath, releasedDelete)).status, 503)
  const arrivedAfterRelease = await staffCall(deletePath, releasedDelete, studioOperationKey(Date.now()))
  assert.equal(arrivedAfterRelease.status, 409)
  assert.equal((await applyReview((await arrivedAfterRelease.json()).text.params.reference.text,
    releasedProject.id, releasedDelete)).status, 409)
  const delayedBody = { ...v4ReleasedDelete, generationProof: releasedProof }
  assert.equal((await staffCall(deletePath, delayedBody, delayedV4Key)).status, 503)
  assert.equal((await staffCall('/api/v1/rpc/studio_checkout', { projectId: releasedProject.id, deviceName: 'Fixture Staff PC' })).status, 200)
  assert.equal((await staffCall(deletePath, delayedBody, delayedV4Key)).status, 409)
  assert.equal(await sql(`SELECT count(*) FROM studio.wristbands WHERE id='${releasedBand.id}'`), '1')
  console.log('PASS wristband deletes arriving before or after release cannot use a closed checkout, even on reacquisition')

  const reviewedProject = { ...facts, id: 'f0108-v4-reviewed-pair' }
  const reviewedBand = { ...bulkFacts, id: 'f0108-v4-offline-child', projectId: reviewedProject.id }
  assert.equal((await receiptRequest('studio_project_facts', reviewedProject, freshStudioKey())).status, 200)
  assert.equal((await receiptRequest('studio_wristband_facts', reviewedBand, freshStudioKey())).status, 200)
  assert.equal((await receiptRequest('codes_register', { wristbandId: reviewedBand.id, projectId: reviewedProject.id,
    source: 'manual', codes: ['FIX-REVIEWED-CHILD'] })).status, 200)
  const childDelete = { key: freshStudioKey(), body: { wristbandId: reviewedBand.id, sourceProjectId: reviewedProject.id } }
  const reviewedParent = await pairedProjectDelete(reviewedProject.id, [childDelete])
  const childReview = await receiptRequest('studio_delete_facts', childDelete.body, childDelete.key)
  assert.equal(childReview.status, 409)
  const childRef = (await childReview.json()).text.params.reference.text
  assert.equal((await applyReview(childRef, reviewedProject.id, childDelete.body)).status, 204)
  const childRoot = childDelete.key.slice(3, -2)
  assert.equal(await sql(`SELECT count(*) FROM system.studio_retirement_authority WHERE wristband_id='${reviewedBand.id}'
    AND delete_root='${childRoot}' AND project_id='${reviewedProject.id}' AND device_id='${device['x-device-id']}'
    AND generations <> '{}'::jsonb`), '1')
  assert.equal(await (await receiptRequest('studio_delete_facts', childDelete.body, retryKey(childDelete.key))).json(), null)
  assert.equal((await receiptRequest('codes_retire', { ...childDelete.body, deleteRoot: childRoot, codes: null }, freshStudioKey())).status, 200)
  assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='FIX-REVIEWED-CHILD'"), 'retired')
  assert.equal((await receiptRequest('studio_delete_facts', reviewedParent.body, reviewedParent.key)).status, 200)
  console.log('PASS Owner Apply records the v4 child receipt consumed by bulk retirement and the project delete')
  const from = { ...facts, id: 'f0108-review-source' }
  const to = { ...facts, id: 'f0108-review-destination' }
  for (const project of [from, to]) {
    assert.equal((await request(factsPath, { body: project, headers: device, key: freshStudioKey() })).status, 200)
  }
  const movedByReview = { ...bulkFacts, id: 'f0108-review-move', projectId: from.id }
  assert.equal((await request(bandFactsPath, { body: movedByReview, headers: device, key: freshStudioKey() })).status, 200)
  const moveIntent = { ...movedByReview, projectId: to.id }
  await sql(`INSERT INTO studio.locks (project_id,user_id,device_id,device_name,since_ms)
    SELECT '${from.id}',id,'${otherDevice}','Fixture Other PC',0 FROM accounts.users WHERE email='${email}'`)
  const heldMoveKey = studioOperationKey(Date.now())
  const heldMove = await request(bandFactsPath, { body: moveIntent, key: heldMoveKey, headers: device })
  const heldMoveRef = (await heldMove.json()).text.params.reference.text
  assert.equal((await applyReview(heldMoveRef, to.id, moveIntent)).status, 409)
  assert.equal(await sql(`SELECT project_id FROM studio.wristbands WHERE id='${movedByReview.id}'`), from.id)
  await sql(`UPDATE studio.locks SET device_id='${device['x-device-id']}' WHERE project_id='${from.id}'`)
  assert.equal((await applyReview(heldMoveRef, to.id, moveIntent)).status, 204)
  assert.equal(await sql(`SELECT project_id FROM studio.wristbands WHERE id='${movedByReview.id}'`), to.id)
  await sql(`UPDATE studio.locks SET device_id='${otherDevice}' WHERE project_id='${from.id}'`)
  assert.equal((await request(bandFactsPath, { body: moveIntent, key: retryKey(heldMoveKey), headers: device })).status, 409)
  console.log('PASS Owner applies one fresh legacy fact/delete and declines modified payloads and superseded generations')

  const ownedRun = { id: randomUUID(), scope: 'all', firstRow: 1, lastRow: 1,
    firstSheet: 1, lastSheet: 1, generatedAtMs: Date.now() }
  const sourceBand = { ...bulkFacts, id: 'f0108-export-owner', projectId: to.id, exportRuns: [ownedRun] }
  assert.equal((await request(bandFactsPath, { body: sourceBand, headers: device, key: freshStudioKey() })).status, 200)
  const foreignRun = { ...sourceBand, id: 'f0108-export-other-band', exportRuns: [{ ...ownedRun, lastRow: 9 }] }
  const foreignReview = await request(bandFactsPath, { body: foreignRun, headers: device, key: studioOperationKey(Date.now()) })
  assert.equal(foreignReview.status, 409)
  assert.equal((await applyReview((await foreignReview.json()).text.params.reference.text, to.id, foreignRun)).status, 409)
  assert.equal(await sql(`SELECT wristband_id || ':' || last_row FROM studio.export_runs WHERE id='${ownedRun.id}'`), `${sourceBand.id}:1`)
  assert.equal(await sql(`SELECT count(*) FROM studio.wristbands WHERE id='${foreignRun.id}'`), '0')
  console.log('PASS export run ownership stays with the original wristband after a conflicting review apply')

  const notIssued = { wristbandId: 'f0108-concurrent-first-issue', codes: ['F8-FIRST-LOCK'] }
  const firstIssue = { ...notIssued, projectId: to.id, source: 'manual' }
  const simultaneousRetire = freshStudioKey()
  const operation = simultaneousRetire.slice(3, 39)
  const lock = 'fixture-before-retirement-commit'
  await sql(`CREATE FUNCTION public.f0108_hold_retirement() RETURNS trigger LANGUAGE plpgsql AS $$
    BEGIN PERFORM pg_advisory_xact_lock(hashtext('${lock}')); RETURN NEW; END; $$;
    CREATE TRIGGER f0108_hold_retirement BEFORE UPDATE OF resolved_at ON system.studio_retirements
      FOR EACH ROW WHEN (NEW.operation_id = '${operation}') EXECUTE FUNCTION public.f0108_hold_retirement()`)
  const unblockRetirement = await blockCommit(lock)
  let firstRegistration
  let retireMissing
  try {
    retireMissing = request('/api/v1/rpc/codes_retire', { body: notIssued, key: simultaneousRetire, headers: device })
    retireMissing.catch(() => {})
    await eventually(async () => await sql(`SELECT count(*) FROM pg_stat_activity
      WHERE wait_event='advisory' AND query LIKE 'UPDATE system.studio_retirements SET resolved_at%'`) === '1',
    'Retirement did not reach its commit boundary')
    firstRegistration = request('/api/v1/rpc/codes_register', { body: firstIssue, headers: device })
    firstRegistration.catch(() => {})
    await eventually(async () => await sql(`SELECT count(*) FROM pg_stat_activity
      WHERE wait_event='advisory' AND query LIKE 'SELECT pg_advisory_xact_lock(hashtext(''studio.wristband:%'`) === '1',
    'First registration did not contend with retirement for the absent wristband')
  } finally {
    await unblockRetirement()
  }
  assert.equal((await retireMissing).status, 200)
  assert.deepEqual(await (await firstRegistration).json(), { taken: [] })
  assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='F8-FIRST-LOCK'"), 'active')
  const movedFacts = { ...sourceBand, id: notIssued.wristbandId, projectId: to.id, exportRuns: [] }
  assert.equal((await request(bandFactsPath, { body: movedFacts, headers: device, key: freshStudioKey() })).status, 200)
  const rangeBody = { wristbandId: notIssued.wristbandId, projectId: to.id, codes: ['F8-RANGE-LOCK'] }
  assert.equal((await request('/api/v1/rpc/codes_reserve_range', { body: rangeBody, headers: device })).status, 200)
  const oldProof = (await (await request('/api/v1/studio/retirement-proof', { body: notIssued, headers: device })).json()).generationProof
  const originalCodeXmin = await sql("SELECT xmin::text FROM studio.issued_codes WHERE code='F8-FIRST-LOCK'")
  assert.equal((await request(bandFactsPath, {
    body: { ...movedFacts, projectId: bulkProject },
    headers: device, key: freshStudioKey(),
  })).status, 200)
  assert.equal(await sql("SELECT xmin::text FROM studio.issued_codes WHERE code='F8-FIRST-LOCK'"), originalCodeXmin)
  assert.equal((await request('/api/v1/rpc/codes_retire', {
    body: { ...notIssued, generationProof: oldProof }, key: freshStudioKey(), headers: device,
  })).status, 409)
  assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='F8-FIRST-LOCK'"), 'active')
  const registrationRetries = [
    { path: '/api/v1/rpc/codes_register', body: { ...firstIssue, projectId: bulkProject }, key: randomUUID(), result: { taken: [] } },
    { path: '/api/v1/rpc/codes_reserve_range', body: { ...rangeBody, projectId: bulkProject }, key: randomUUID(), result: null },
  ]
  for (const { path, body, key, result } of registrationRetries) {
    const response = await request(path, { body, key, headers: device })
    assert.equal(response.status, 200)
    assert.deepEqual(await response.json(), result)
    const projects = await sql(`SELECT array_to_json(replay_projects) FROM system.idempotency WHERE key='${key}'`)
    assert.deepEqual(JSON.parse(projects), [bulkProject, to.id].sort())
  }
  await sql(`INSERT INTO studio.locks (project_id,user_id,device_id,device_name,since_ms)
    SELECT '${to.id}',id,'${otherDevice}','Fixture Other PC',0 FROM accounts.users WHERE email='${email}'`)
  for (const { path, body, key } of registrationRetries) {
    const refused = await request(path, { body, key, headers: device })
    assert.equal(refused.status, 503)
    assert.equal((await refused.json()).text.key, 'error.studio.notHolder')
  }
  await sql(`DELETE FROM studio.locks WHERE project_id='${to.id}'`)
  for (const { path, body, key } of registrationRetries) {
    assert.equal((await request(path, { body, key, headers: device })).status, 200)
  }
  assert.equal((await request('/api/v1/rpc/codes_retire', {
    body: { ...notIssued, generationProof: oldProof }, key: freshStudioKey(), headers: device,
  })).status, 409)
  assert.equal(await sql("SELECT project_id || ':' || status FROM studio.issued_codes WHERE code='F8-FIRST-LOCK'"), `${bulkProject}:active`)
  console.log('PASS absent wristband registration waits through retirement commit, facts alone invalidate proof, and both registration replays require the original project')

  const oldBand = 'fixture-legacy-ack'
  const oldKey = studioOperationKey(Date.now())
  assert.equal((await request('/api/v1/rpc/studio_wristband_facts', {
    body: { ...bulkFacts, id: oldBand }, headers: device,
  })).status, 200)
  // Model exactly what F01-05 committed. The legacy claim carried neither a
  // fingerprint nor a project list. The savepoint audit survives the upgrade.
  await sql(`BEGIN;
    INSERT INTO studio.issued_codes (code,wristband_id,project_id,source,status,issued_at_ms)
    VALUES ('F8-LEGACY-ACK','${oldBand}','${bulkProject}','imported','active',0);
    SELECT set_config('kemxtri.audit_actor',(SELECT id FROM accounts.users WHERE email='${email}'),true),
           set_config('kemxtri.audit_reason','studio_delete_facts',true);
    INSERT INTO system.idempotency (user_id,key,command,status,body,created_at_ms)
    SELECT id,'${oldKey}','studio_delete_facts',200,'null',floor(extract(epoch FROM clock_timestamp())*1000)::bigint
    FROM accounts.users WHERE email='${email}';
    SAVEPOINT rpc_handler;
    DELETE FROM studio.wristbands WHERE id='${oldBand}';
    RELEASE SAVEPOINT rpc_handler;
    COMMIT;`)
  const replayOldDelete = (key = oldKey) => request(deletePath, {
    body: { wristbandId: oldBand }, key, headers: device,
  })
  await sql(`UPDATE studio.locks SET device_id='${otherDevice}' WHERE project_id='${bulkProject}'`)
  assert.equal((await replayOldDelete()).status, 409)
  assert.equal(await sql(`SELECT count(*) FROM system.studio_retirement_authority WHERE wristband_id='${oldBand}'`), '0')
  await sql(`UPDATE studio.locks SET device_id='${device['x-device-id']}' WHERE project_id='${bulkProject}'`)
  assert.equal((await request(deletePath, { body: {}, key: oldKey, headers: device })).status, 409)
  const uncertain = await replayOldDelete()
  assert.equal(uncertain.status, 409)
  const recovery = (await uncertain.json()).text.params.reference.text
  assert.match(recovery, /^[a-f0-9-]{36}$/)
  assert.equal((await applyReview(recovery, bulkProject, { wristbandId: oldBand })).status, 409)
  assert.equal((await request(bandFactsPath, { body: { ...bulkFacts, id: oldBand }, headers: device })).status, 200)
  const changedAttempt = await replayOldDelete(retryKey(oldKey))
  assert.equal(changedAttempt.status, 409)
  assert.equal((await changedAttempt.json()).text.params.reference.text, recovery)
  const confirmedScope = { projectId: bulkProject, reason: 'Fixture verified project in Studio export' }
  assert.equal((await request(`/api/v1/operations/studio-legacy-replays/${recovery}/acknowledge`, {
    body: { ...confirmedScope, projectId: 'unrelated-fixture-project' }, headers: device,
  })).status, 409)
  assert.equal((await request(`/api/v1/operations/studio-legacy-replays/${recovery}/acknowledge`, {
    body: confirmedScope, headers: device,
  })).status, 204)
  const oldReply = await replayOldDelete(retryKey(oldKey, 2))
  assert.equal(oldReply.status, 200)
  assert.equal(await oldReply.json(), null)
  assert.equal(await sql(`SELECT count(*) FROM studio.wristbands WHERE id='${oldBand}'`), '1')
  assert.equal(await sql(`SELECT count(*) FROM audit.audit_logs WHERE target_type='studio.wristbands'
    AND target_ref->>'id'='${oldBand}' AND action='delete'`), '1')
  assert.equal(await sql(`SELECT count(*) FROM system.idempotency WHERE key IN ('${retryKey(oldKey)}', '${retryKey(oldKey, 2)}')`), '0')
  await sql(`DELETE FROM studio.wristbands WHERE id='${oldBand}'`)
  assert.equal((await request(deletePath, { body: { projectId: 'unrelated-fixture-project' }, key: oldKey, headers: device })).status, 409)
  const followKey = studioOperationKey(Date.now())
  const oldRetirement = () => request('/api/v1/rpc/codes_retire', {
    body: { wristbandId: oldBand, codes: null }, key: followKey, headers: device,
  })
  // A purged deletion can retry as a no-op. It must never renew the old deletion authority.
  assert.equal((await request(deletePath, { body: { wristbandId: oldBand }, key: randomUUID(), headers: device })).status, 200)
  assert.equal(await sql(`SELECT count(*) FROM system.studio_retirement_authority WHERE wristband_id='${oldBand}'`), '0')
  const oldNext = await oldRetirement()
  assert.equal(oldNext.status, 409)
  const followRef = (await oldNext.json()).text.params.reference.text
  const laterRegistration = { wristbandId: oldBand, projectId: bulkProject, source: 'imported', codes: ['F8-LEGACY-ACK'] }
  const explicit = (id) => request(`/api/v1/operations/studio-retirements/${id}/retire`, {
    body: confirmedScope, headers: device,
  })
  // Make the first snapshot stale by retiring and then reissuing its code.
  assert.equal((await request('/api/v1/rpc/codes_retire', {
    body: { wristbandId: oldBand, codes: ['F8-LEGACY-ACK'] }, headers: device,
  })).status, 200)
  assert.equal((await request('/api/v1/rpc/codes_register', { body: laterRegistration, headers: device })).status, 200)
  assert.equal((await explicit(followRef)).status, 409)
  assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='F8-LEGACY-ACK'"), 'active')
  assert.equal((await request(`/api/v1/operations/studio-retirements/${followRef}/dismiss`, {
    body: { reason: 'Fixture preserves the newer generation' }, headers: device,
  })).status, 204)
  assert.equal(await (await oldRetirement()).json(), null)
  const newKey = studioOperationKey(Date.now())
  const newRetirement = () => request('/api/v1/rpc/codes_retire', {
    body: { wristbandId: oldBand, codes: ['F8-LEGACY-ACK'] }, key: newKey, headers: device,
  })
  const needsReview = await newRetirement()
  assert.equal(needsReview.status, 409)
  const freshRef = (await needsReview.json()).text.params.reference.text
  assert.equal((await explicit(freshRef)).status, 204)
  assert.equal((await explicit(freshRef)).status, 409)
  assert.equal(await (await newRetirement()).json(), null)
  assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='F8-LEGACY-ACK'"), 'retired')
  const unboundRetireKey = studioOperationKey(Date.now())
  await sql(`INSERT INTO system.idempotency (user_id,key,command,status,body,created_at_ms)
    SELECT id,'${unboundRetireKey}','codes_retire',200,'null',floor(extract(epoch FROM clock_timestamp())*1000)::bigint
      FROM accounts.users WHERE email='${email}'`)
  const retryUnboundRetirement = (suffix) => request('/api/v1/rpc/codes_retire', {
    body: { wristbandId: oldBand, codes: ['F8-LEGACY-ACK'] }, key: retryKey(unboundRetireKey, suffix), headers: device,
  })
  const unboundAck = await retryUnboundRetirement(1)
  assert.equal(unboundAck.status, 409)
  const unboundReference = (await unboundAck.json()).text.params.reference.text
  assert.equal((await request(`/api/v1/operations/studio-legacy-replays/${unboundReference}/acknowledge`, {
    body: confirmedScope, headers: device,
  })).status, 204)
  assert.equal(await (await retryUnboundRetirement(2)).json(), null)
  await sql(`UPDATE studio.locks SET device_id='${otherDevice}' WHERE project_id='${bulkProject}'`)
  assert.equal((await retryUnboundRetirement(3)).status, 409)
  await sql(`UPDATE studio.locks SET device_id='${device['x-device-id']}' WHERE project_id='${bulkProject}'`)
  assert.equal(await sql(`SELECT count(*) FROM audit.audit_logs WHERE target_type='studio.wristbands'
    AND target_ref->>'id'='${oldBand}' AND action='delete'`), '2')
  console.log('PASS ambiguous legacy ACK and retirement require separate review and only a fresh confirmed generation can be retired')

  const purgedAt = Date.now() - 8 * 24 * 60 * 60 * 1000
  const purgedKey = studioOperationKey(purgedAt)
  const purgedProjectKey = studioOperationKey(purgedAt)
  const noOpDeleteKey = studioOperationKey(purgedAt)
  const noOpRetireKey = studioOperationKey(purgedAt)
  const purgedFactsKey = studioOperationKey(purgedAt)
  const purgedBand = { ...bulkFacts, id: 'f0108-restored-after-purge' }
  const purgedProject = { ...facts, id: 'f0108-restored-project' }
  const noOpBand = { ...bulkFacts, id: 'f0108-absent-during-old-delete' }
  assert.equal((await request(bandFactsPath, { body: purgedBand, headers: device })).status, 200)
  assert.equal((await request(factsPath, { body: purgedProject, headers: device })).status, 200)
  await sql(`BEGIN;
    SELECT set_config('kemxtri.audit_actor',(SELECT id FROM accounts.users WHERE email='${email}'),true),
           set_config('kemxtri.audit_reason','studio_delete_facts',true);
    INSERT INTO system.idempotency (user_id,key,command,status,body,created_at_ms)
    SELECT id,attempt.key,attempt.command,200,'null',${purgedAt} FROM accounts.users
    CROSS JOIN (VALUES ('${purgedKey}', 'studio_delete_facts'), ('${purgedProjectKey}', 'studio_delete_facts'),
      ('${noOpDeleteKey}', 'studio_delete_facts'), ('${noOpRetireKey}', 'codes_retire'),
      ('${purgedFactsKey}', 'studio_wristband_facts')) AS attempt(key,command) WHERE email='${email}';
    SAVEPOINT rpc_handler;
    DELETE FROM studio.wristbands WHERE id='${purgedBand.id}';
    DELETE FROM studio.wristbands WHERE id='${noOpBand.id}';
    UPDATE studio.issued_codes SET status='retired' WHERE wristband_id='${noOpBand.id}';
    DELETE FROM studio.projects WHERE id='${purgedProject.id}';
    RELEASE SAVEPOINT rpc_handler;
    COMMIT;`)
  assert.equal(await sql(`SELECT status FROM system.idempotency WHERE key='${purgedKey}'`), '200')
  // This is the F01-05 hard purge used before v3 retained claim tombstones.
  const historicalPurgeKeys = [purgedKey, purgedProjectKey, noOpDeleteKey, noOpRetireKey, purgedFactsKey]
    .map((key) => `'${key}'`).join(',')
  await sql(`DELETE FROM system.idempotency WHERE key IN (${historicalPurgeKeys})
    AND created_at_ms < ${Date.now() - 7 * 24 * 60 * 60 * 1000}`)
  assert.equal(await sql(`SELECT count(*) FROM system.idempotency WHERE key IN (${historicalPurgeKeys})`), '0')
  const restoredIn = 'f0108-restored-in-other-project'
  assert.equal((await request(factsPath, { body: { ...facts, id: restoredIn }, headers: device })).status, 200)
  assert.equal((await request(bandFactsPath, {
    body: { ...purgedBand, projectId: restoredIn, name: 'Restored generation' }, headers: device,
  })).status, 200)
  const retryPurged = (key) => request(deletePath, { body: { wristbandId: purgedBand.id }, key, headers: device })
  const blockedPurge = await retryPurged(purgedKey)
  assert.equal(blockedPurge.status, 409)
  const purgeReview = (await blockedPurge.json()).text.params.reference.text
  assert.equal((await (await retryPurged(retryKey(purgedKey))).json()).text.params.reference.text, purgeReview)
  assert.equal(await sql(`SELECT status FROM system.idempotency WHERE key='${purgedKey}'`), '0')
  assert.equal((await request(`/api/v1/operations/studio-legacy-replays/${purgeReview}/acknowledge`, {
    body: confirmedScope, headers: device,
  })).status, 204)
  assert.equal(await sql(`SELECT project_hint || ':' || project_id FROM system.studio_legacy_replays WHERE id='${purgeReview}'`),
    `${restoredIn}:${bulkProject}`)
  assert.equal(await (await retryPurged(retryKey(purgedKey, 2))).json(), null)
  assert.equal(await sql(`SELECT name FROM studio.wristbands WHERE id='${purgedBand.id}'`), 'Restored generation')
  assert.equal(await sql(`SELECT count(*) FROM system.studio_retirement_authority WHERE wristband_id='${purgedBand.id}'`), '0')
  assert.equal(await sql(`SELECT count(*) FROM audit.audit_logs WHERE target_type='studio.wristbands'
     AND target_ref->>'id'='${purgedBand.id}' AND action='delete'`), '1')
  assert.equal((await request(factsPath, { body: { ...purgedProject, name: 'Restored project' }, headers: device })).status, 200)
  const retryProject = (key) => request(deletePath, { body: { projectId: purgedProject.id }, key, headers: device })
  const projectReview = await retryProject(purgedProjectKey)
  assert.equal(projectReview.status, 409)
  const projectReference = (await projectReview.json()).text.params.reference.text
  assert.equal((await request(`/api/v1/operations/studio-legacy-replays/${projectReference}/acknowledge`, {
    body: { ...confirmedScope, projectId: purgedProject.id }, headers: device,
  })).status, 204)
  assert.equal(await (await retryProject(retryKey(purgedProjectKey))).json(), null)
  assert.equal(await sql(`SELECT name FROM studio.projects WHERE id='${purgedProject.id}'`), 'Restored project')
  console.log('PASS historical Hub deletion, seven-day hard purge and restored ID require acknowledgement without a second delete')

  assert.equal((await request(bandFactsPath, {
    body: { ...noOpBand, name: 'First publication after historical ACK' }, headers: device,
  })).status, 200)
  assert.equal((await request('/api/v1/rpc/codes_register', {
    body: { wristbandId: noOpBand.id, projectId: bulkProject, source: 'manual', codes: ['F8-NEW-AFTER-NOOP'] }, headers: device,
  })).status, 200)
  for (const [path, body, key] of [
    [deletePath, { wristbandId: noOpBand.id }, noOpDeleteKey],
    ['/api/v1/rpc/codes_retire', { wristbandId: noOpBand.id, codes: ['F8-NEW-AFTER-NOOP'] }, noOpRetireKey],
    [bandFactsPath, { ...noOpBand, name: 'Older accepted facts' }, purgedFactsKey],
  ]) {
    assert.equal((await request(path, { body, key, headers: device })).status, 409)
  }
  assert.equal(await sql(`SELECT name FROM studio.wristbands WHERE id='${noOpBand.id}'`), 'First publication after historical ACK')
  assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='F8-NEW-AFTER-NOOP'"), 'active')
  console.log('PASS purged no-op delete and retirement plus stale facts cannot touch the first published generation')

  const runKey = randomUUID()
  const report = { wristbandId: noOpBand.id, material: 'fixture-unstocked', sheets: 1,
    reference: 'Fixture offline run', runKey, printedAtMs: Date.now() }
  const reportKey = freshStudioKey()
  const returnKey = freshStudioKey()
  const reportResult = await (await rpc('production_event', report, reportKey)).json()
  assert.equal(typeof reportResult.held, 'boolean')
  assert.equal(await (await rpc('production_return', { runKey }, returnKey)).json(), null)
  await sql(`UPDATE system.idempotency SET created_at_ms=0 WHERE key IN ('${reportKey}', '${returnKey}'); SELECT system.expire_idempotency(1)`)
  assert.deepEqual(await (await rpc('production_event', report, retryKey(reportKey))).json(), reportResult)
  assert.equal(await (await rpc('production_return', { runKey }, retryKey(returnKey))).json(), null)
  assert.equal(await sql(`SELECT count(*) FROM system.idempotency WHERE key IN ('${reportKey}', '${returnKey}') AND NOT result_expired`), '2')
  console.log('PASS production event and return keep original outcomes after purge and suffix retry')

  const historicalRun = { ...report, runKey: randomUUID(), reference: 'Fixture historically accepted run' }
  const historicalReport = await (await rpc('production_event', historicalRun)).json()
  const historicalRunKey = studioOperationKey(Date.now() - 8 * 24 * 60 * 60 * 1000)
  const historicalReturnKey = studioOperationKey(Date.now() - 8 * 24 * 60 * 60 * 1000)
  const otherwiseOpen = { ...report, runKey: randomUUID(), reference: 'Fixture open control run' }
  assert.deepEqual(await (await rpc('production_event', otherwiseOpen)).json(), { held: false })
  await sql(`DELETE FROM system.studio_production_reports WHERE run_key='${historicalRun.runKey}';
    INSERT INTO system.idempotency (user_id,key,command,status,body,created_at_ms)
    SELECT id, key, command, 200, body::jsonb, 0 FROM accounts.users
    CROSS JOIN (VALUES ('${historicalRunKey}', 'production_event', '{"held":false}'),
                      ('${historicalReturnKey}', 'production_return', 'null')) AS historical(key,command,body)
    WHERE email='${email}';
    DELETE FROM system.idempotency WHERE key IN ('${historicalRunKey}', '${historicalReturnKey}') AND created_at_ms < 1`)
  assert.equal(await (await rpc('production_return', { runKey: historicalRun.runKey })).json(), null)
  const acknowledgeProduction = (id, payload) => request(`/api/v1/operations/studio-legacy-replays/${id}/acknowledge`, {
    body: { request: payload, reason: 'Fixture confirmed the original production payload and root from the Studio archive' },
  })
  const productionReview = async (response) => {
    assert.equal(response.status, 409)
    const ref = (await response.json()).text.params.reference.text
    assert.match(ref, /^[a-f0-9-]{36}$/)
    return ref
  }
  const unusedRunKey = randomUUID()
  for (const [command, body, changed, key, outcome] of [
    ['production_event', historicalRun, { ...historicalRun, runKey: unusedRunKey }, historicalRunKey, historicalReport],
    ['production_return', { runKey: historicalRun.runKey }, { runKey: otherwiseOpen.runKey }, historicalReturnKey, null],
  ]) {
    const ref = await productionReview(await rpc(command, changed, retryKey(key)))
    assert.equal(await productionReview(await rpc(command, body, retryKey(key, 2))), ref)
    assert.equal(await sql(`SELECT status=0 AND request_fingerprint IS NULL FROM system.idempotency WHERE key='${retryKey(key)}'`), 't')
    assert.equal((await acknowledgeProduction(ref, changed)).status, 409)
    assert.equal((await acknowledgeProduction(ref, body)).status, 204)
    assert.deepEqual(await (await rpc(command, body, retryKey(key, 3))).json(), outcome)
    assert.equal((await rpc(command, changed, retryKey(key, 4))).status, 409)
    assert.equal(await sql(`SELECT count(*) FROM system.outbox_events WHERE request_key='${retryKey(key)}'`), '0')
  }
  assert.equal(await sql(`SELECT count(*) FROM studio.production_runs WHERE run_key='${unusedRunKey}'`), '0')
  assert.equal(await sql(`SELECT state FROM studio.production_runs WHERE run_key='${otherwiseOpen.runKey}'`), 'taken')
  console.log('PASS purged v7 report and return roots fence changed run keys and recover only the Owner-attested original result')

  const alternateRun = { ...report, runKey: randomUUID(), reference: 'Fixture other real report by the same actor' }
  assert.deepEqual(await (await rpc('production_event', alternateRun)).json(), historicalReport)
  assert.equal(await (await rpc('production_return', { runKey: alternateRun.runKey })).json(), null)
  const retainedReportKey = studioOperationKey(Date.now())
  const retainedReturnKey = studioOperationKey(Date.now())
  await sql(`INSERT INTO system.idempotency (user_id,key,command,status,body,created_at_ms)
    SELECT id, key, command, 200, body::jsonb, 0 FROM accounts.users
    CROSS JOIN (VALUES ('${retainedReportKey}', 'production_event', '{"held":false}'),
                      ('${retainedReturnKey}', 'production_return', 'null')) AS legacy(key,command,body)
    WHERE email='${email}'`)
  for (const [command, body, changed, key, outcome] of [
    ['production_event', historicalRun, alternateRun, retainedReportKey, historicalReport],
    ['production_return', { runKey: historicalRun.runKey }, { runKey: alternateRun.runKey }, retainedReturnKey, null],
  ]) {
    const review = await productionReview(await rpc(command, changed, retryKey(key)))
    assert.equal(await productionReview(await rpc(command, body, retryKey(key, 2))), review)
    assert.equal(await sql(`SELECT r.request_fingerprint IS NULL AND i.request_fingerprint IS NULL
      FROM system.studio_legacy_replays r JOIN system.idempotency i USING (user_id,key,scope) WHERE r.id='${review}'`), 't')
    assert.equal((await acknowledgeProduction(review, body)).status, 204)
    const replay = await rpc(command, body, retryKey(key, 3))
    assert.equal(replay.status, 200)
    assert.deepEqual(await replay.json(), outcome)
    assert.equal((await rpc(command, changed, retryKey(key, 4))).status, 409)
    assert.equal(await sql(`SELECT count(*) FROM system.outbox_events WHERE request_key='${key}'`), '0')
  }
  console.log('PASS retained NULL production claims require the original outcome and an exact Owner-attested payload across suffixes')

  const unsentReport = { ...report, runKey: randomUUID(), reference: 'Fixture offline Studio item verified as unsent' }
  for (const [command, body, outcome, state] of [
    ['production_event', unsentReport, { held: false }, 'taken'],
    ['production_return', { runKey: unsentReport.runKey }, null, 'returned'],
  ]) {
    const key = studioOperationKey(Date.now())
    const ref = await productionReview(await rpc(command, body, key))
    const apply = () => request(`/api/v1/operations/studio-legacy-replays/${ref}/apply`, {
      body: { request: body, reason: 'Fixture verified original archived intent was never accepted' },
    })
    assert.equal((await acknowledgeProduction(ref, body)).status, 409)
    assert.equal((await apply()).status, 204)
    assert.equal((await apply()).status, 409)
    assert.deepEqual(await (await rpc(command, body, retryKey(key))).json(), outcome)
    assert.equal(await sql(`SELECT state FROM studio.production_runs WHERE run_key='${unsentReport.runKey}'`), state)
  }
  console.log('PASS Owner applies each verified unsent Studio production intent once and retries only read the committed result')

  const returnOnly = { ...report, runKey: randomUUID() }
  assert.equal(await (await rpc('production_return', { runKey: returnOnly.runKey })).json(), null)
  const notReported = await rpc('production_event', returnOnly, freshStudioKey())
  assert.equal(notReported.status, 409)
  assert.equal((await notReported.json()).text.key, 'error.studio.runReturned')
  const prefix = 'X'.repeat(60)
  const paper = { ...item('F0108-PAPER'), uom: 'sheet' }
  const paperResult = await request(addItem, { body: paper, key: randomUUID() })
  assert.equal(paperResult.status, 201)
  const { id: paperId } = await paperResult.json()
  assert.match(paperId, /^[a-f0-9-]{36}$/)
  assert.equal((await rpc('record_inventory_stock_movement', {
    id: paperId, input: { ...stock.input, quantity: 10, reference: 'F0108-PAPER' },
  })).status, 200)
  const fullRun = { ...report, material: paper.name, runKey: randomUUID(), reference: `${prefix}first full reference` }
  const exact60 = { ...fullRun, runKey: randomUUID(), reference: prefix }
  for (const historic of [fullRun, exact60]) {
    assert.deepEqual(await (await rpc('production_event', historic)).json(), { held: false })
    assert.equal(await (await rpc('production_return', { runKey: historic.runKey })).json(), null)
    await sql(`DELETE FROM system.studio_production_reports WHERE run_key='${historic.runKey}'`)
    assert.equal(await sql(`SELECT reference FROM studio.production_runs WHERE run_key='${historic.runKey}'`), prefix)
    assert.equal((await rpc('production_event', { ...historic, reference: `${prefix}different suffix` }, freshStudioKey())).status, 409)
    const historicKey = freshStudioKey()
    const review = await productionReview(await rpc('production_event', historic, historicKey))
    assert.equal((await acknowledgeProduction(review, historic)).status, 204)
    assert.deepEqual(await (await rpc('production_event', historic, retryKey(historicKey))).json(), { held: false })
  }
  const spaced = { ...fullRun, runKey: randomUUID(), reference: `  ${prefix} spaced journal memo  `, legacyPadding: 'z'.repeat(1400) }
  assert.deepEqual(await (await rpc('production_event', spaced)).json(), { held: false })
  await sql(`DELETE FROM system.studio_production_reports WHERE run_key='${spaced.runKey}'`)
  const spacedStock = await sql(`SELECT count(*) FROM inventory.stock_movements WHERE item_id='${paperId}'`)
  const spacedKey = freshStudioKey()
  const trimmed = { ...spaced, reference: spaced.reference.trim() }
  const spacedReview = await productionReview(await rpc('production_event', trimmed, spacedKey))
  assert.equal(await sql(`SELECT request_fingerprint IS NULL FROM system.idempotency WHERE key='${spacedKey}'`), 't')
  assert.equal(await sql(`SELECT count(*) FROM system.studio_production_reports WHERE run_key='${spaced.runKey}'`), '0')
  assert.equal(await sql(`SELECT review_generation->>'productionRunKey' FROM system.studio_legacy_replays WHERE id='${spacedReview}'`), spaced.runKey)
  assert.equal((await acknowledgeProduction(spacedReview, trimmed)).status, 409)
  assert.equal((await acknowledgeProduction(spacedReview, exact60)).status, 409)
  const unrelated = { ...spaced, runKey: randomUUID() }
  assert.equal((await request(`/api/v1/operations/studio-legacy-replays/${spacedReview}/apply`, {
    body: { request: unrelated, reason: 'Fixture attempts to apply an unrelated run to historical review' },
  })).status, 409)
  assert.equal(await sql(`SELECT count(*) FROM studio.production_runs WHERE run_key='${unrelated.runKey}'`), '0')
  assert.equal(await productionReview(await rpc('production_event', spaced, retryKey(spacedKey))), spacedReview)
  assert.equal((await acknowledgeProduction(spacedReview, spaced)).status, 204)
  assert.deepEqual(await (await rpc('production_event', spaced, retryKey(spacedKey))).json(), { held: false })
  assert.equal((await rpc('production_event', trimmed, retryKey(spacedKey, 2))).status, 409)
  assert.equal((await rpc('production_event', trimmed, freshStudioKey())).status, 409)
  assert.equal(await sql(`SELECT count(*) FROM inventory.stock_movements WHERE item_id='${paperId}'`), spacedStock)
  const snapshot = await sql(`SELECT count(*) FROM inventory.stock_movements WHERE item_id='${paperId}'`)
  await sql(`DELETE FROM system.studio_production_reports WHERE run_key='${fullRun.runKey}';
    UPDATE finance.entries SET source='fixture_archived_production' WHERE source='production' AND reversal_of IS NULL AND source_id =
      (SELECT movement_id FROM studio.production_runs WHERE run_key='${fullRun.runKey}')`)
  const ambiguousKey = freshStudioKey()
  const ambiguous = await rpc('production_event', fullRun, ambiguousKey)
  assert.equal(ambiguous.status, 409)
  const productionRef = (await ambiguous.json()).text.params.reference.text
  assert.match(productionRef, /^[a-f0-9-]{36}$/)
  const wrongFull = { ...fullRun, reference: `${prefix}different suffix` }
  assert.equal(await productionReview(await rpc('production_event', wrongFull, retryKey(ambiguousKey))), productionRef)
  assert.equal((await acknowledgeProduction(productionRef, fullRun)).status, 204)
  assert.deepEqual(await (await rpc('production_event', fullRun, retryKey(ambiguousKey))).json(), { held: false })
  assert.equal((await rpc('production_event', wrongFull, retryKey(ambiguousKey, 2))).status, 409)
  assert.equal(await sql(`SELECT count(*) FROM inventory.stock_movements WHERE item_id='${paperId}'`), snapshot)
  console.log('PASS legacy journal recovers complete production references and truncated-only evidence enters review without another stock effect')
  const openLegacyRun = { ...report, runKey: randomUUID(), reference: 'Fixture existing legacy report' }
  const oldOpenResult = await (await rpc('production_event', openLegacyRun)).json()
  await sql(`DELETE FROM system.studio_production_reports WHERE run_key='${openLegacyRun.runKey}'`)
  assert.equal((await rpc('production_event', { ...openLegacyRun, sheets: 2 }, freshStudioKey())).status, 409)
  assert.deepEqual(await (await rpc('production_event', openLegacyRun, freshStudioKey())).json(), oldOpenResult)
  console.log('PASS new roots recover matching open runs by recorded business evidence and decline a return-only tombstone')

  const previousProject = 'f0108-wristband-original'
  const currentProject = 'f0108-wristband-current'
  const movedBand = 'f0108-moved-band'
  for (const id of [previousProject, currentProject]) {
    assert.equal((await request(factsPath, { body: { ...facts, id }, headers: device })).status, 200)
  }
  assert.equal((await request('/api/v1/rpc/studio_wristband_facts', {
    body: { ...bulkFacts, id: movedBand, projectId: previousProject }, headers: device,
  })).status, 200)
  const holderProcess = spawn(bin('psql'), ['-h', '127.0.0.1', '-p', String(pgPort), '-U', 'fixture',
    '-d', 'postgres', '-XAtq', '-v', 'ON_ERROR_STOP=1'], {
    env: { ...baseEnv, PGPASSWORD: password }, stdio: ['pipe', 'ignore', 'inherit'], windowsHide: true,
  })
  const holderExit = once(holderProcess, 'exit')
  const moveKey = randomUUID()
  const deleteMoved = () => request(deletePath, {
    body: { wristbandId: movedBand }, key: moveKey, headers: device,
  })
  try {
    holderProcess.stdin.write(`BEGIN; SELECT pg_advisory_xact_lock(hashtext('studio.project:${previousProject}'));\n`)
    await eventually(async () => await sql(`SELECT count(*) FROM pg_stat_activity WHERE state='idle in transaction'
      AND query LIKE '%studio.project:${previousProject}%'`) === '1', 'Fixture never acquired original project lock')
    const pendingDelete = deleteMoved()
    pendingDelete.catch(() => {})
    await eventually(async () => await sql("SELECT count(*) FROM pg_stat_activity WHERE wait_event='advisory' AND query LIKE 'SELECT pg_advisory_xact_lock%'") === '1',
      'Delete never reached the original project guard')
    holderProcess.stdin.end(`UPDATE studio.wristbands SET project_id='${currentProject}' WHERE id='${movedBand}'; COMMIT;\n`)
    assert.deepEqual(await holderExit, [0, null])
    const changedProject = await pendingDelete
    assert.equal(changedProject.status, 409)
    assert.equal((await changedProject.json()).text.key, 'error.studio.locked')
  } finally {
    if (holderProcess.exitCode === null) holderProcess.kill()
    await holderExit
  }
  assert.equal(await sql(`SELECT count(*) FROM system.idempotency WHERE key='${moveKey}'`), '0')
  assert.equal(await sql(`SELECT project_id FROM studio.wristbands WHERE id='${movedBand}'`), currentProject)
  assert.equal(await (await deleteMoved()).json(), null)
  assert.equal(await sql(`SELECT replay_projects::text FROM system.idempotency WHERE key='${moveKey}'`), `{${currentProject}}`)
  await sql(`INSERT INTO studio.locks (project_id,user_id,device_id,device_name,since_ms)
    SELECT '${currentProject}',id,'${otherDevice}','Fixture Other PC',0 FROM accounts.users WHERE email='${email}'`)
  assert.equal((await deleteMoved()).status, 409)
  console.log('PASS a concurrent wristband move rolls back the claim and replay guards the project authorized by the successful retry')

  const cascadeProject = { ...facts, id: 'f0108-recreated-cascade' }
  const cascadeBand = { ...bulkFacts, id: 'f0108-recreated-band', projectId: cascadeProject.id }
  assert.equal((await receiptRequest('studio_project_facts', cascadeProject, freshStudioKey())).status, 200)
  assert.equal((await receiptRequest('studio_wristband_facts', cascadeBand, freshStudioKey())).status, 200)
  const cascadeChild = await pairedDelete(cascadeBand.id, cascadeProject.id)
  const cascadeParent = await pairedProjectDelete(cascadeProject.id, [cascadeChild])
  const prematureParent = await pairedProjectDelete(cascadeProject.id, [cascadeChild])
  assert.equal((await receiptRequest('studio_delete_facts', prematureParent.body, prematureParent.key)).status, 409)
  assert.equal((await receiptRequest('studio_delete_facts', { projectId: cascadeProject.id }, freshStudioKey())).status, 409)
  assert.equal((await receiptRequest('studio_delete_facts', { wristbandId: cascadeBand.id }, freshStudioKey())).status, 409)
  for (const key of [undefined, randomUUID()]) {
    const noProof = await receiptRequest('studio_delete_facts', { projectId: cascadeProject.id }, key)
    assert.equal(noProof.status, 409)
    assert.equal((await noProof.json()).text.key, 'error.studio.deleteProofRequired')
  }
  assert.equal((await receiptRequest('studio_delete_facts', { projectId: 'f0108-unpublished-empty-project' })).status, 200)
  // Model the Studio wipe epoch using only this fixture's project. Then
  // publish a new incarnation with exactly the old IDs.
  await sql(`DELETE FROM studio.wristbands WHERE id='${cascadeBand.id}';
    DELETE FROM studio.projects WHERE id='${cascadeProject.id}';
    INSERT INTO audit.target_generations (target_type,generation) VALUES ('studio.projects',1), ('studio.wristbands',1)
    ON CONFLICT (target_type) DO UPDATE SET generation=audit.target_generations.generation+1;`)
  assert.equal((await receiptRequest('studio_project_facts', cascadeProject, freshStudioKey())).status, 200)
  assert.equal((await receiptRequest('studio_wristband_facts', cascadeBand, freshStudioKey())).status, 200)
  assert.equal((await receiptRequest('studio_delete_facts', cascadeChild.body, cascadeChild.key)).status, 409)
  assert.equal((await receiptRequest('studio_delete_facts', cascadeParent.body, cascadeParent.key)).status, 409)
  assert.equal(await sql(`SELECT count(*) FROM studio.wristbands WHERE project_id='${cascadeProject.id}'`), '1')
  assert.equal(await sql(`SELECT count(*) FROM system.studio_retirement_authority WHERE wristband_id='${cascadeBand.id}'`), '0')
  console.log('PASS project delete requires originating child receipts and leaves generations restored after wipe intact')

  const registryProject = { ...facts, id: 'f0108-registry-after-cascade' }
  const registryBand = { ...bulkFacts, id: 'f0108-registry-child-band', projectId: registryProject.id }
  assert.equal((await receiptRequest('studio_project_facts', registryProject, freshStudioKey())).status, 200)
  assert.equal((await receiptRequest('studio_wristband_facts', registryBand, freshStudioKey())).status, 200)
  const registryChild = await pairedDelete(registryBand.id, registryProject.id)
  const registryParent = await pairedProjectDelete(registryProject.id, [registryChild])
  assert.equal((await receiptRequest('studio_delete_facts', registryChild.body, registryChild.key)).status, 200)
  assert.equal((await receiptRequest('codes_register', { projectId: registryProject.id, wristbandId: registryBand.id,
    source: 'manual', codes: ['FIX-REGISTER-AFTER-DELETE'] })).status, 200)
  assert.equal(await sql(`SELECT count(*) FROM studio.wristbands WHERE id='${registryBand.id}'`), '0')
  assert.equal((await receiptRequest('studio_delete_facts', registryParent.body, registryParent.key)).status, 409)
  assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='FIX-REGISTER-AFTER-DELETE'"), 'active')
  assert.equal(await sql(`SELECT count(*) FROM studio.projects WHERE id='${registryProject.id}'`), '1')
  console.log('PASS a new code generation registered ahead of replacement facts blocks its previous parent deletion')

  await sql(`UPDATE system.idempotency SET created_at_ms=0 WHERE key IN ('${keys.first}', '${studioKey}');
             SELECT system.expire_idempotency(1)`)
  assert.equal(await sql(`SELECT result_expired FROM system.idempotency WHERE key='${keys.first}'`), 't')
  assert.equal(await sql(`SELECT result_expired FROM system.idempotency WHERE key='${studioKey}'`), 'f')
  assert.equal((await request(addItem, { body: item('F0108-RESTART'), key: keys.first })).status, 409)
  assert.equal(await sql("SELECT count(*) FROM inventory.items WHERE code='F0108-RESTART'"), '1')
  console.log('PASS expiry clears the result and protects the claim from a second write')

  await sql('DELETE FROM accounts.sessions')
  assert.equal((await rpc('add_inventory_item', { input: raceItem }, keys.race)).status, 401)
  await signIn()
  assert.equal((await rpc('add_inventory_item', { input: raceItem }, keys.race)).status, 200)
  console.log('PASS current session check before replay')

  await sql(`CREATE FUNCTION public.f0108_fixture_invite_filter() RETURNS trigger LANGUAGE plpgsql AS $$
    BEGIN
      UPDATE accounts.users SET kind='attendee', role=NULL
      WHERE id=NEW.user_id AND email='f0108-invite-rollback@example.invalid';
      RETURN NEW;
    END;
    $$;
    CREATE TRIGGER f0108_fixture_invite_filter AFTER INSERT ON accounts.links
    FOR EACH ROW EXECUTE FUNCTION public.f0108_fixture_invite_filter();`)
  const invite = { email: 'f0108-invite-rollback@example.invalid', name: 'Fixture Rollback', role: 'staff' }
  const invitationKey = randomUUID()
  const inviteFirst = await rpc('invite_user', invite, invitationKey)
  assert.equal(inviteFirst.status, 404)
  const inviteReplay = await rpc('invite_user', invite, invitationKey)
  assert.equal(inviteReplay.status, 404)
  assert.deepEqual(await inviteReplay.json(), await inviteFirst.json())
  assert.equal(await sql("SELECT count(*) FROM accounts.users WHERE email='f0108-invite-rollback@example.invalid'"), '0')
  assert.equal(await sql(`SELECT status FROM system.idempotency WHERE key='${invitationKey}'`), '404')
  await delay(600)
  assert.ok(!api.output.join('').includes(invite.email), 'Rolled-back invitation reached delivery sink')
  assert.ok(!worker.output.join('').includes(invite.email), 'Rolled-back invitation reached the Worker')
  assert.equal(await sql('SELECT count(*) FROM notifications.deliveries'), '0')
  assert.equal(await sql("SELECT count(*) FROM system.jobs WHERE consumer='notifications.email'"), '0')
  assert.deepEqual(await readdir(mailDir), [])
  const privateInvite = { ...invite, email: 'f0108-capture@example.invalid' }
  assert.equal((await rpc('invite_user', privateInvite, randomUUID())).status, 200)
  await eventually(async () => (await readdir(mailDir)).some((name) => name.endsWith('.txt')), 'Local invitation was not captured')
  const [linkFile] = (await readdir(mailDir)).filter((name) => name.endsWith('.txt'))
  const link = new URL((await readFile(join(mailDir, linkFile), 'utf8')).trim())
  assert.equal(link.origin, origin)
  assert.ok(link.searchParams.has('token'))
  for (const child of [api, worker]) {
    assert.ok(!child.output.join('').includes(link.searchParams.get('token')))
    assert.ok(!child.output.join('').includes(privateInvite.email))
  }
  assert.equal(await sql("SELECT state FROM notifications.deliveries WHERE kind='internal-invitation'"), 'local_captured')
  assert.equal(await sql("SELECT count(*) FROM notifications.deliveries WHERE recipient IS NOT NULL OR link IS NOT NULL OR display_name IS NOT NULL"), '0')
  console.log('PASS invitation callback remains silent when the handler rolls back and caches 404')

  {
    await stop(worker)
    const retainedKey = randomUUID()
    assert.equal((await request(addItem, { body: item('F0108-RESTOREQUEUE'), key: retainedKey })).status, 201)
    const retainedJob = await sql(`SELECT j.id FROM system.jobs j JOIN system.outbox_events e ON e.id=j.outbox_id
      WHERE e.request_key='${retainedKey}' AND j.state='pending'`)
    assert.match(retainedJob, /^[a-f0-9-]{36}$/)
    await stop(api)
    const fallbackEnv = { ...appEnv, KEMXTRI_COMPATIBILITY_WRITER: 'true', ORGANIZER_ORIGIN: 'https://organizer.example.invalid' }
    await run(resolve(fallbackPath ?? apiPath), ['verify-schema'], { env: fallbackEnv, timeout: 10_000 })
    api = start(fallbackPath ?? apiPath, 'Rollback writer', fallbackEnv)
    const fallbackWorker = start(workerPath, 'Compatibility Worker', fallbackEnv)
    await healthy(api)
    await eventually(() => fallbackWorker.output.join('').includes('Core Worker connected'), 'Compatibility Worker did not start')
    assert.equal((await rpc('add_inventory_item', { input: raceItem }, keys.race)).status, 200)
    assert.equal((await rpc('add_inventory_item', { input: { ...raceItem, name: 'Changed again' } }, keys.race)).status, 409)
    assert.equal((await rpc('add_inventory_item', { input: item('F0108-RESTART') }, keys.first)).status, 409)
    assert.equal(await (await rpc('codes_retire', retirement, studioKey)).json(), null)
    assert.equal((await rpc('codes_retire', { ...retirement, codes: ['F8B'] }, studioKey)).status, 409)
    assert.equal(await (await request('/api/v1/rpc/codes_retire', {
      body: { wristbandId: oldBand, codes: [] }, key: retryKey(unboundRetireKey, 4), headers: device,
    })).json(), null)
    assert.equal((await deliver(payment('fallback-capture'))).status, 404)
    assert.equal(await sql("SELECT count(*) FROM inventory.items WHERE code='F0108-RACE'"), '1')
    assert.equal(await sql(`SELECT count(*) FROM system.outbox_events WHERE request_key='${keys.race}'`), '1')
    const nonLocal = { email: 'f0108-nonlocal@example.invalid', name: 'Fixture Nonlocal', role: 'staff' }
    assert.equal((await rpc('invite_user', nonLocal, randomUUID())).status, 200)
    await eventually(() => /kind=internal-invitation notification=[0-9a-f-]{36} status=unconfigured/.test(fallbackWorker.output.join('')), 'Nonlocal invitation status missing')
    for (const child of [api, fallbackWorker]) assert.ok(!child.output.join('').includes(nonLocal.email))
    assert.deepEqual(await readdir(mailDir), [linkFile])
    const fallbackWriteKey = randomUUID()
    assert.equal((await request(addItem, { body: item('F0108-COMPAT-WRITE'), key: fallbackWriteKey })).status, 201)
    assert.equal(await sql(`SELECT count(*) FROM system.outbox_events WHERE request_key='${fallbackWriteKey}'`), '0')
    assert.equal(await sql(`SELECT state FROM system.jobs WHERE id='${retainedJob}'`), 'pending')
    const compatFacts = { ...facts, id: 'f0108-fallback-review' }
    const compatReviewKey = studioOperationKey(Date.now())
    const compatFactsReview = await request(factsPath, { body: compatFacts, key: compatReviewKey, headers: device })
    const compatApplyRef = (await compatFactsReview.json()).text.params.reference.text
    const compatRetireInput = { wristbandId: 'f8-band', codes: ['F8-UNKNOWN'] }
    const compatRetire = await request('/api/v1/rpc/codes_retire', {
      body: compatRetireInput, key: studioOperationKey(Date.now()), headers: device,
    })
    const compatRetireRef = (await compatRetire.json()).text.params.reference.text
    const compatBundle = 'Fixture fallback bundle after HTTP disconnect'
    const compatBundleSha = createHash('sha256').update(compatBundle).digest('hex')
    const compatBundleProject = 'f0108-fallback-bundle'
    const compatBundleQuery = new URLSearchParams({ baseVersion: '0', release: 'true', sha256: compatBundleSha, name: 'Fixture fallback bundle' })
    const compatibilityLock = 'fixture-before-owner-compatibility-commit'
    await sql(`CREATE FUNCTION public.f0108_hold_owner_mutation() RETURNS trigger LANGUAGE plpgsql AS $$
      BEGIN PERFORM pg_advisory_xact_lock(hashtext('${compatibilityLock}')); RETURN NEW; END; $$;
      CREATE TRIGGER f0108_hold_owner_apply BEFORE INSERT ON studio.projects
        FOR EACH ROW WHEN (NEW.id = '${compatFacts.id}') EXECUTE FUNCTION public.f0108_hold_owner_mutation();
      CREATE TRIGGER f0108_hold_owner_retire BEFORE UPDATE ON studio.issued_codes
        FOR EACH ROW WHEN (OLD.code = 'F8-UNKNOWN' AND NEW.status = 'retired')
        EXECUTE FUNCTION public.f0108_hold_owner_mutation();
      CREATE TRIGGER f0108_hold_bundle BEFORE INSERT ON studio.bundles
        FOR EACH ROW WHEN (NEW.project_id = '${compatBundleProject}') EXECUTE FUNCTION public.f0108_hold_owner_mutation()`)
    const compatEventsAbort = new AbortController()
    const compatEvents = await request('/api/v1/events', { signal: compatEventsAbort.signal })
    assert.equal(compatEvents.status, 200)
    const compatReader = compatEvents.body.getReader()
    const decoder = new TextDecoder()
    let buffered = ''
    const nextStudioEvent = async () => {
      const marker = /event:\s*changed\s+data:\s*\{"topic":"studio"\}/
      for (;;) {
        const found = marker.exec(buffered)
        if (found) {
          buffered = buffered.slice(found.index + found[0].length)
          return
        }
        const next = await compatReader.read()
        assert.equal(next.done, false)
        buffered += decoder.decode(next.value, { stream: true })
      }
    }
    const disconnectBeforeCommit = async (mutation, statement) => {
      const release = await blockCommit(compatibilityLock)
      const connection = new AbortController()
      try {
        const rejected = assert.rejects(mutation(connection.signal), { name: 'AbortError' })
        rejected.catch(() => {})
        await eventually(async () => await sql(`SELECT count(*) FROM pg_stat_activity
          WHERE wait_event='advisory' AND query LIKE '${statement}%'`) === '1',
        'Owner mutation did not pause before commit')
        connection.abort()
        await rejected
      } finally {
        connection.abort()
        await release()
      }
      await Promise.race([nextStudioEvent(), delay(10_000).then(() => assert.fail('Fallback mutation SSE timeout after disconnect'))])
    }
    try {
      await disconnectBeforeCommit(
        (signal) => applyReview(compatApplyRef, compatFacts.id, compatFacts, signal), 'INSERT INTO studio.projects',
      )
      assert.equal(await sql(`SELECT name FROM studio.projects WHERE id='${compatFacts.id}'`), compatFacts.name)
      await disconnectBeforeCommit(
        (signal) => request(`/api/v1/operations/studio-retirements/${compatRetireRef}/retire`, {
          body: { projectId: 'f8-project', reason: 'Fixture confirms generation in fallback' }, headers: device, signal,
        }), 'UPDATE studio.issued_codes c SET status',
      )
      assert.equal(await sql("SELECT status FROM studio.issued_codes WHERE code='F8-UNKNOWN'"), 'retired')
      await disconnectBeforeCommit(
        (signal) => fetch(`${origin}/api/v1/studio/bundles/${compatBundleProject}?${compatBundleQuery}`, {
          method: 'PUT', headers: { ...device, authorization: `Bearer ${token}` }, body: compatBundle, signal,
        }), 'INSERT INTO studio.bundles',
      )
      assert.equal(await sql(`SELECT version FROM studio.bundles WHERE project_id='${compatBundleProject}'`), '1')
      const downloaded = await request(`/api/v1/studio/bundles/${compatBundleProject}/latest`)
      assert.equal(downloaded.status, 200)
      assert.equal(await downloaded.text(), compatBundle)
    } finally {
      compatEventsAbort.abort()
      await compatReader.cancel().catch(() => {})
    }
    assert.equal(await sql(`SELECT count(*) FROM system.outbox_events WHERE request_key='${compatReviewKey}'`), '0')
    console.log('PASS fallback Owner resolutions and bundle check-in publish live SSE on commit after their HTTP connections close')
    await stop(fallbackWorker)
    await stop(api)
    api = start(apiPath, 'Restored active writer')
    await healthy(api)
    const restoredWorker = start(workerPath, 'Restored active Worker')
    await eventually(async () => await sql(`SELECT state FROM system.jobs WHERE id='${retainedJob}'`) === 'succeeded', 'Active Worker did not recover retained queue')
    await stop(restoredWorker)
    console.log('PASS compatible writer rollback of committed operation')
  }
  await acceptedComparators()
} catch (error) {
  console.error(`Fixture failed: ${error.name}: ${String(error.message).split('\n')[0]}`)
  if (typeof error.stderr === 'string' && error.stderr) {
    const secrets = [password, callbackToken, lookupKey, token].filter(Boolean)
    const diagnostic = secrets.reduce((value, secret) => value.replaceAll(secret, '[fixture-secret]'), error.stderr)
    console.error(diagnostic.trim().split(/\r?\n/).filter(line => /^(ERROR:|KEMXTRI:)/.test(line)).slice(0, 3).join('\n'))
  }
  const site = error.stack?.split('\n').find((line) => line.includes('f01-08-runtime.mjs:'))
  if (site) console.error(site.trim())
  if (typeof error.actual === 'number' && typeof error.expected === 'number') {
    console.error(`Actual ${error.actual}, expected ${error.expected}`)
  }
  process.exitCode = 1
} finally {
  for (const child of children) await stop(child)
  await new Promise((done) => provider.close(done))
  if (pgStarted) await run(bin('pg_ctl'), ['stop', '-D', cluster, '-m', 'fast', '-w'], { env: baseEnv, timeout: 20_000 })
}
