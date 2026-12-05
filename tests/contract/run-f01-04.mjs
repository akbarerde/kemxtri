import assert from "node:assert/strict"
import { execFileSync, spawn } from "node:child_process"
import { randomUUID } from "node:crypto"
import { once } from "node:events"
import { mkdir, mkdtemp, realpath, rm, writeFile } from "node:fs/promises"
import { createServer as createHttpServer, request } from "node:http"
import { createServer } from "node:net"
import { tmpdir } from "node:os"
import { basename, dirname, join, resolve } from "node:path"
import { setTimeout as delay } from "node:timers/promises"

const [binaryPath, ...args] = process.argv.slice(2)
const workerFlag = args.indexOf("--worker")
const workerPath = workerFlag === -1 ? null : args[workerFlag + 1]
assert.ok(
  workerFlag === -1 || workerPath,
  "Pass the Core Worker executable after --worker",
)
const fixtures = args.filter(
  (arg, index) =>
    arg !== "--hold" &&
    index !== workerFlag &&
    (workerFlag === -1 || index !== workerFlag + 1),
)
assert.ok(binaryPath, "Pass the path to the Core API binary")
assert.ok(fixtures.length > 0, "Pass one or more contract fixtures")
const binary = await realpath(resolve(binaryPath))
const temp = await realpath(tmpdir())
const prefix = "kemxtri-f01-04-"
const scratch = await mkdtemp(join(temp, prefix))
const container = basename(scratch)
const databasePassword = randomUUID()
const email = "f01-04-owner@example.test"
const timeout = 30_000
const fixtureDatabase = process.env.F01_04_DATABASE_URL
if (fixtureDatabase) {
  const url = new URL(fixtureDatabase)
  assert.equal(url.protocol, "postgresql:")
  assert.equal(url.hostname, "127.0.0.1")
  assert.equal(url.username, "fixture")
  assert.match(url.pathname, /^\/f0104_[a-f0-9]+$/)
}

function command(executable, args, env = process.env) {
  return execFileSync(executable, args, {
    env,
    encoding: "utf8",
    timeout,
    windowsHide: true,
  }).trim()
}

async function waitForReady(check, description) {
  const deadline = Date.now() + timeout
  do {
    if (await check()) return
    await delay(250)
  } while (Date.now() < deadline)
  throw new Error(`${description} did not become ready`)
}

async function localPort() {
  const listener = createServer().listen(0, "127.0.0.1")
  await once(listener, "listening")
  const { port } = listener.address()
  await new Promise((finish) => listener.close(finish))
  return port
}

let api
let worker
let trace
try {
  let databaseUrl = fixtureDatabase
  if (!databaseUrl) {
    command(
      "docker",
      [
        "run",
        "--detach",
        "--rm",
        "--pull=never",
        "--name",
        container,
        "--publish",
        "127.0.0.1::5432",
        "--tmpfs",
        "/var/lib/postgresql/data:rw",
        "--env",
        "POSTGRES_USER=fixture",
        "--env",
        "POSTGRES_DB=fixture",
        "--env",
        "POSTGRES_PASSWORD",
        "postgres:17",
      ],
      { ...process.env, POSTGRES_PASSWORD: databasePassword },
    )
    const address = command("docker", ["port", container, "5432/tcp"])
    assert.match(address, /^127\.0\.0\.1:\d+$/)
    await waitForReady(() => {
      try {
        command("docker", [
          "exec",
          container,
          "pg_isready",
          "-q",
          "-h",
          "127.0.0.1",
          "-U",
          "fixture",
        ])
        return true
      } catch {
        return false
      }
    }, "PostgreSQL")
    console.log(command("docker", ["exec", container, "postgres", "--version"]))
    databaseUrl = `postgresql://fixture:${databasePassword}@${address}/fixture`
  }

  const port = await localPort()
  const origin = `http://127.0.0.1:${port}`
  const env = {
    SystemRoot: process.env.SystemRoot,
    PATH: process.env.PATH,
    TEMP: scratch,
    TMP: scratch,
    HOST: "127.0.0.1",
    PORT: String(port),
    ORGANIZER_ORIGIN: origin,
    MARKETPLACE_ORIGIN: `http://localhost:${port}`,
    DATABASE_URL: databaseUrl,
    DATA_DIR: join(scratch, "data"),
    ORGANIZER_DIR: process.env.F01_04_ORGANIZER_DIR ?? scratch,
    MARKETPLACE_DIR: scratch,
  }
  const owner = command(
    binary,
    ["create-owner", "--email", email, "--name", "F01-04 Owner"],
    env,
  )
  const password = /^Password: (.+)$/m.exec(owner)?.[1].trim()
  assert.ok(password, "Synthetic owner password was missing")

  api = spawn(binary, [], {
    env,
    stdio: ["ignore", "ignore", "pipe"],
    windowsHide: true,
  })
  let diagnostics = ""
  api.stderr.setEncoding("utf8").on("data", (chunk) => {
    diagnostics = (diagnostics + chunk).slice(-1000)
  })
  api.on("error", (error) => {
    diagnostics = error.message
  })
  await waitForReady(async () => {
    if (api.exitCode !== null || !api.pid) {
      throw new Error(
        `Core API failed to start: ${diagnostics.replaceAll(databasePassword, "[redacted]")}`,
      )
    }
    try {
      const health = await fetch(`${origin}/api/health`, {
        signal: AbortSignal.timeout(2000),
      })
      return health.ok && (await health.json()).ok === true
    } catch {
      return false
    }
  }, "Core API")

  if (workerPath) {
    worker = spawn(await realpath(resolve(workerPath)), [], {
      env,
      stdio: ["ignore", "pipe", "inherit"],
      windowsHide: true,
    })
    let ready = false
    let output = ""
    worker.stdout.setEncoding("utf8").on("data", (chunk) => {
      output += chunk
      ready ||= output.includes("Core Worker connected")
    })
    await waitForReady(() => {
      assert.equal(worker.exitCode, null, "Core Worker exited before starting")
      return ready
    }, "Core Worker")
  }

  const signIn = await fetch(`${origin}/api/auth/sign-in/email`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ email, password }),
    signal: AbortSignal.timeout(timeout),
  })
  assert.equal(signIn.status, 200, "Synthetic internal sign-in")
  const { token } = await signIn.json()
  assert.ok(token, "Synthetic session token was missing")
  const test = spawn(
    process.execPath,
    ["--test", "--test-concurrency=1", ...fixtures],
    {
      env: { ...process.env, F01_04_ORIGIN: origin, F01_04_TOKEN: token },
      stdio: "inherit",
      windowsHide: true,
    },
  )
  const [code] = await once(test, "exit")
  assert.equal(code, 0, "Contract fixture failed")
  if (args.includes("--hold")) {
    const profile = join(scratch, "console")
    const handoff = join(scratch, "console-session.json")
    trace = createHttpServer((incoming, outgoing) => {
      const upstream = request(
        {
          hostname: "127.0.0.1",
          port,
          method: incoming.method,
          path: incoming.url,
          headers: { ...incoming.headers, host: `127.0.0.1:${port}` },
        },
        (response) => {
          outgoing.writeHead(response.statusCode, response.headers)
          if (
            incoming.method === "POST" &&
            incoming.url === "/v1/admin/inventory/items"
          ) {
            const requestId = response.headers["x-request-id"]
            if (
              response.headers["content-type"] === "application/problem+json"
            ) {
              const chunks = []
              response.on("data", (chunk) => chunks.push(chunk))
              response.on("end", () => {
                const json = JSON.parse(Buffer.concat(chunks).toString("utf8"))
                console.log("Console inventory", response.statusCode, {
                  code: json.code,
                  requestIdMatches:
                    Boolean(requestId) && json.request_id === requestId,
                })
              })
            } else {
              console.log("Console inventory", response.statusCode, {
                requestIdPresent: Boolean(requestId),
              })
            }
          }
          response.pipe(outgoing)
        },
      )
      upstream.on("error", () => outgoing.destroy())
      outgoing.on("close", () => upstream.destroy())
      incoming.pipe(upstream)
    }).listen(0, "127.0.0.1")
    await once(trace, "listening")
    const consoleOrigin = `http://127.0.0.1:${trace.address().port}`
    await mkdir(profile)
    await writeFile(
      handoff,
      JSON.stringify({ origin: consoleOrigin, token, profile }),
      {
        mode: 0o600,
      },
    )
    console.log(`Core fixture ${origin}; synthetic session file ${handoff}`)
    process.stdin.resume()
    await once(process.stdin, "data")
    process.stdin.pause()
  }
} finally {
  if (trace) {
    trace.closeAllConnections()
    await new Promise((finish) => trace.close(finish))
  }
  for (const child of [worker, api]) {
    if (child?.pid && child.exitCode === null && child.signalCode === null) {
      const stopped = once(child, "exit")
      child.kill()
      await stopped
    }
  }
  try {
    if (!fixtureDatabase)
      command("docker", ["container", "rm", "--force", "--volumes", container])
  } catch (error) {
    if (!String(error).includes("No such container")) throw error
  } finally {
    const target = await realpath(scratch)
    assert.equal(dirname(target), temp)
    assert.ok(basename(target).startsWith(prefix))
    await rm(target, { recursive: true, force: true })
  }
}
