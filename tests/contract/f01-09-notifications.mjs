// F01-09 HTTP smoke: verification, reset and invitation-style links go through the queue
// and the Worker, and the logs stay free of addresses and tokens.
//
// node tests/contract/f01-09-notifications.mjs <core-api> <core-worker>
// Environment: F01_09_DATABASE_URL (fresh disposable PostgreSQL on loopback) and
// F01_09_PG_CONTAINER (the container name, used for psql). Synthetic data only.
import assert from "node:assert/strict"
import { spawn, execFile } from "node:child_process"
import { mkdtemp, mkdir, readdir, readFile, rm } from "node:fs/promises"
import http from "node:http"
import net from "node:net"
import { tmpdir } from "node:os"
import { join, resolve } from "node:path"
import { setTimeout as delay } from "node:timers/promises"
import { promisify } from "node:util"

const run = promisify(execFile)
const [apiPath, workerPath] = process.argv.slice(2)
const databaseUrl = process.env.F01_09_DATABASE_URL
const container = process.env.F01_09_PG_CONTAINER
assert.ok(apiPath && workerPath && databaseUrl && container, "pass binaries and set F01_09_* variables")
assert.equal(new URL(databaseUrl).hostname, "127.0.0.1")

const scratch = await mkdtemp(join(tmpdir(), "kemxtri-f0109-"))
const mailDir = join(scratch, "mail")
await mkdir(mailDir)
const port = await new Promise((done) => {
  const server = net.createServer().listen(0, "127.0.0.1", () => {
    const { port } = server.address()
    server.close(() => done(port))
  })
})
const organizer = `http://127.0.0.1:${port}`
const env = {
  ...Object.fromEntries(
    Object.entries(process.env).filter(([key]) =>
      ["systemroot", "path", "temp", "tmp"].includes(key.toLowerCase())
    )
  ),
  DATABASE_URL: databaseUrl,
  DATA_DIR: join(scratch, "data"),
  HOST: "127.0.0.1",
  PORT: String(port),
  ORGANIZER_ORIGIN: organizer,
  MARKETPLACE_ORIGIN: `http://localhost:${port}`,
  HUB_LOCAL_MAIL_DIR: mailDir,
}
const children = []
function start(path) {
  const child = spawn(resolve(path), [], { env, windowsHide: true })
  const output = []
  for (const stream of [child.stdout, child.stderr]) stream.on("data", (chunk) => output.push(String(chunk)))
  children.push(child)
  return { child, output }
}

function request(method, path, body) {
  return new Promise((done, fail) => {
    const payload = body === undefined ? null : JSON.stringify(body)
    const req = http.request(
      {
        host: "127.0.0.1",
        port,
        method,
        path,
        headers: {
          host: `127.0.0.1:${port}`,
          origin: organizer,
          ...(payload ? { "content-type": "application/json", "content-length": Buffer.byteLength(payload) } : {}),
        },
      },
      (res) => {
        res.resume()
        res.on("end", () => done({ status: res.statusCode, location: res.headers.location }))
      }
    )
    req.on("error", fail)
    req.end(payload)
  })
}

async function sql(text) {
  const { stdout } = await run("docker", [
    "exec", container, "psql", "-U", "postgres", "-d", new URL(databaseUrl).pathname.slice(1), "-XAtq", "-c", text,
  ])
  return stdout.trim()
}

async function eventually(check, message) {
  for (let attempt = 0; attempt < 200; attempt++) {
    const value = await check()
    if (value) return value
    await delay(100)
  }
  assert.fail(message)
}

async function captured(prefix, known) {
  return eventually(async () => {
    const name = (await readdir(mailDir)).find(
      (file) => file.startsWith(prefix) && file.endsWith(".txt") && !known.has(file)
    )
    if (!name) return null
    known.add(name)
    return new URL((await readFile(join(mailDir, name), "utf8")).trim())
  }, `${prefix} link was not captured`)
}

let outputs
try {
  const api = start(apiPath)
  await eventually(async () => (await request("GET", "/api/health").catch(() => ({}))).status === 200, "Core did not start")
  const worker = start(workerPath)
  outputs = [api.output, worker.output]
  const seen = new Set()
  const email = "f0109-account@example.test"
  const password = "Synthetic-pass-1"
  const secrets = [email]

  assert.equal((await request("POST", "/api/auth/sign-up/email", { name: "Synthetic Person", email, password })).status, 204)
  const verification = await captured("verification-", seen)
  assert.equal(verification.origin, organizer)
  secrets.push(verification.searchParams.get("token"))
  const verified = await request("GET", verification.pathname + verification.search)
  assert.equal(verified.location, "/verify-email?verified=true")
  assert.equal(await sql("SELECT count(*) FROM notifications.deliveries WHERE kind='verification' AND state='local_captured'"), "1")

  assert.equal((await request("POST", "/api/auth/request-password-reset", { email: "f0109-unknown@example.test" })).status, 204)
  assert.equal((await request("POST", "/api/auth/request-password-reset", { email })).status, 204)
  const reset = await captured("password-reset-", seen)
  const token = reset.searchParams.get("token")
  secrets.push(token)
  assert.equal(reset.pathname, "/reset-password")
  const changed = await request("POST", "/api/auth/reset-password", { token, newPassword: "Synthetic-pass-2" })
  assert.equal(changed.status, 204)
  assert.equal(await sql("SELECT count(*) FROM notifications.deliveries WHERE kind='password-reset'"), "1")
  assert.equal(await sql("SELECT count(*) FROM notifications.deliveries"), "2")

  // A second request replaces the first link: one email may be captured, never two valid links.
  assert.equal((await request("POST", "/api/auth/request-password-reset", { email })).status, 204)
  assert.equal((await request("POST", "/api/auth/request-password-reset", { email })).status, 204)
  await eventually(
    async () => (await sql("SELECT count(*) FROM notifications.deliveries WHERE state='queued'")) === "0",
    "Queue did not drain"
  )
  assert.equal(await sql("SELECT count(*) FROM notifications.deliveries WHERE kind='password-reset'"), "3")
  assert.ok(Number(await sql("SELECT count(*) FROM notifications.deliveries WHERE state='local_captured' AND kind='password-reset'")) >= 1)
  assert.equal(await sql("SELECT count(*) FROM notifications.deliveries WHERE state IN ('local_captured','superseded')"), "4")
  assert.equal(
    await sql("SELECT count(*) FROM notifications.deliveries WHERE state<>'queued' AND (recipient IS NOT NULL OR link IS NOT NULL OR display_name IS NOT NULL)"),
    "0"
  )
  assert.equal(await sql("SELECT count(*) FROM system.outbox_events WHERE data::text ~ '@|token'"), "0")
  assert.equal(await sql("SELECT count(*) FROM system.jobs WHERE consumer='notifications.email' AND state='succeeded'"), "4")

  for (const output of outputs) {
    const text = output.join("")
    for (const secret of secrets) assert.ok(!text.includes(secret), "A secret reached a process log")
  }
  assert.match(outputs[1].join(""), /\[mail\] kind=verification notification=[0-9a-f-]{36} status=local_captured attempt=1/)
  console.log("PASS verification, reset, replacement and redaction through Core and the Worker")
} finally {
  for (const child of children) child.kill()
  await delay(500)
  await rm(scratch, { recursive: true, force: true })
}
