// Local lab only: drives sign-in, verification, reset, sign-out and revocation
// through the real login UI of a loopback provider, with synthetic accounts.
// Start the lab, run provision.mjs for http://localhost:18092 (Main),
// http://localhost:18091 (Organizer) and http://localhost:18093 (Team), copy
// operator.pat into the same folder, then with a disposable database:
//   KEMXTRI_F01_06_DATABASE_URL=postgresql://...@127.0.0.1:<port>/f0106_idp \
//   node infra/deployment/idp/lab/flows.mjs <playwright-core-dir> <core-binary> <lab-dir> <smtp-sink-container>
import assert from "node:assert/strict"
import { execFile, spawn } from "node:child_process"
import { createHash, randomBytes } from "node:crypto"
import { once } from "node:events"
import {
  access,
  mkdir,
  mkdtemp,
  readFile,
  rm,
  writeFile,
} from "node:fs/promises"
import { createServer as createHttpServer } from "node:http"
import { createRequire } from "node:module"
import { connect, createServer } from "node:net"
import { tmpdir } from "node:os"
import { dirname, extname, join, resolve } from "node:path"
import { setTimeout as delay } from "node:timers/promises"
import { promisify } from "node:util"
import { poll, readConfig } from "../revocation-adapter.mjs"

const [playwright, coreArgument, labArgument, sink] = process.argv.slice(2)
assert.ok(
  playwright && coreArgument && labArgument && sink,
  "Usage: flows.mjs <playwright-core-dir> <core-binary> <lab-dir> <smtp-sink-container>"
)
const database = new URL(process.env.KEMXTRI_F01_06_DATABASE_URL)
assert.ok(["127.0.0.1", "localhost"].includes(database.hostname))
assert.match(database.pathname, /^\/f0106_/)
const core = resolve(coreArgument)
const worker = join(dirname(core), `kemxtri-worker${extname(core)}`)
await access(worker)
const lab = resolve(labArgument)
const clients = JSON.parse(await readFile(join(lab, "clients.json"), "utf8"))
assert.equal(new URL(clients.issuer).hostname, "127.0.0.1")
const operator = (await readFile(join(lab, "operator.pat"), "utf8")).trim()
const { chromium } = createRequire(import.meta.url)(resolve(playwright))

const ports = { main: 18092, organizer: 18091, team: 18093 }
const app = Object.fromEntries(
  Object.entries(ports).map(([name, port]) => [
    name,
    `http://localhost:${port}`,
  ])
)
const scratch = await mkdtemp(join(tmpdir(), "kemxtri-f0106-idp-"))
await mkdir(join(scratch, "mail"))
const revocationSecret = randomBytes(32).toString("hex")
const env = {
  PATH: process.env.PATH,
  SystemRoot: process.env.SystemRoot,
  DATABASE_URL: database.href,
  DATA_DIR: scratch,
  HUB_LOCAL_MAIL_DIR: join(scratch, "mail"),
  HOST: "127.0.0.1",
  PORT: String(ports.organizer),
  MARKETPLACE_ORIGIN: app.main,
  ORGANIZER_ORIGIN: app.organizer,
  TEAM_ORIGIN: app.team,
  OIDC_ISSUER: clients.issuer,
  OIDC_WEB_CLIENT_ID: clients.webClientId,
  OIDC_WEB_CLIENT_SECRET: clients.webClientSecret,
  OIDC_CONSOLE_CLIENT_ID: clients.consoleClientId,
  OIDC_STUDIO_CLIENT_ID: clients.studioClientId,
  OIDC_TRUSTED_AUDIENCES: [
    clients.projectId,
    clients.webClientId,
    clients.consoleClientId,
    clients.studioClientId,
  ].join(","),
  OIDC_REVOCATION_SECRET: revocationSecret,
  OIDC_END_SESSION_URL: `${clients.issuer}/oidc/v1/end_session`,
  OIDC_ALLOW_LOOPBACK_HTTP: "true",
}
await writeFile(join(scratch, "revocation"), revocationSecret, { mode: 0o600 })
const adapter = readConfig({
  ZITADEL_URL: clients.issuer,
  CORE_URL: app.organizer,
  OIDC_ISSUER: clients.issuer,
  ZITADEL_TOKEN_FILE: join(lab, "zitadel-viewer-token"),
  OIDC_REVOCATION_SECRET_FILE: join(scratch, "revocation"),
  ADAPTER_STATE_FILE: join(scratch, "cursor.json"),
  ADAPTER_ALLOW_LOOPBACK_HTTP: "true",
})

const processes = []
const servers = []
let browser
const pass = (text) => console.log(`PASS: ${text}`)

async function startCore() {
  const spawnService = (binary) => {
    const child = spawn(binary, [], { env, windowsHide: true, stdio: "ignore" })
    processes.push(child)
    return child
  }
  const service = spawnService(core)
  for (let attempt = 0; ; attempt++) {
    assert.ok(attempt < 80 && service.exitCode === null, "Core did not start")
    const health = await fetch(`${app.organizer}/api/health`).catch(() => null)
    if (health?.ok) break
    await delay(250)
  }
  spawnService(worker)
  // Core listens once; the other web origins forward to it with their Host.
  for (const port of [ports.main, ports.team]) {
    const server = createServer((socket) => {
      const upstream = connect(ports.organizer, "127.0.0.1")
      socket.pipe(upstream).pipe(socket)
      socket.on("error", () => upstream.destroy())
      upstream.on("error", () => socket.destroy())
    })
    server.listen(port, "127.0.0.1")
    await once(server, "listening")
    servers.push(server)
  }
}

async function provider(path, body) {
  const response = await fetch(`${clients.issuer}${path}`, {
    method: "POST",
    headers: {
      authorization: `Bearer ${operator}`,
      "content-type": "application/json",
    },
    body: JSON.stringify(body),
    redirect: "error",
    signal: AbortSignal.timeout(30_000),
  })
  const text = await response.text()
  assert.ok(response.ok, `${path} returned ${response.status}`)
  return JSON.parse(text)
}

const run = randomBytes(4).toString("hex")
const newPassword = () => `Synthetic-${randomBytes(9).toString("base64url")}-9a`
const password = newPassword()

async function createPerson(role, verified = true) {
  const email = `${role}-${run}@example.test`
  const created = await provider("/v2/users/human", {
    username: email,
    profile: { givenName: role, familyName: "Synthetic" },
    email: verified ? { email, isVerified: true } : { email, sendCode: {} },
    password: { password, changeRequired: false },
  })
  return { email, id: created.userId }
}

const docker = promisify(execFile)
const mailNames = async () =>
  (await docker("docker", ["exec", sink, "ls", "/mail"])).stdout
    .split("\n")
    .filter(Boolean)
    .sort()

/** The code in the newest mail of one kind for one synthetic address. */
async function mailedCode(email, subject) {
  for (let attempt = 0; attempt < 60; attempt++) {
    for (const name of (await mailNames()).reverse()) {
      const { stdout } = await docker("docker", [
        "exec",
        sink,
        "cat",
        `/mail/${name}`,
      ])
      if (!stdout.includes(`To: ${email}`)) continue
      if (!stdout.includes(`Subject: ${subject}`)) continue
      const code = /[?&]code=([A-Za-z0-9]+)/.exec(stdout)?.[1]
      if (code) return code
    }
    await delay(500)
  }
  throw new Error(`no "${subject}" mail arrived`)
}

const onProvider = (page) => new URL(page.url()).origin === clients.issuer
async function submit(page, button = "Continue") {
  const before = page.url()
  await page.getByRole("button", { name: button }).first().click()
  await page.waitForURL((url) => url.href !== before, { timeout: 30_000 })
}

/** Walks the provider pages until the browser is back at an application. */
async function signIn(page, start, person, secret = password) {
  if (start) await page.goto(start, { timeout: 60_000 })
  const seen = []
  for (let step = 0; step < 12 && onProvider(page); step++) {
    await page.waitForLoadState("networkidle").catch(() => {})
    if (!onProvider(page)) break
    const path = new URL(page.url()).pathname.replace("/ui/v2/login", "")
    seen.push(path)
    if (path === "/loginname") {
      await page.locator("input[name=loginName]").fill(person.email)
      await submit(page)
    } else if (path === "/password") {
      await page.locator("input[name=password]").fill(secret)
      await submit(page)
    } else if (path === "/verify") {
      const code = await mailedCode(person.email, "Verify email")
      await page.locator("input[name=code]").fill(code)
      await submit(page)
    } else if (path.startsWith("/mfa") || path.startsWith("/passkey")) {
      await submit(page, "Skip")
    } else {
      // Redirect pages move on by themselves.
      await delay(1_000)
    }
  }
  assert.ok(!onProvider(page), `sign-in stopped at ${seen.join(" > ")}`)
  return seen
}

const page = async () =>
  (await browser.newContext({ locale: "en-US" })).newPage()
const session = async (tab, origin) =>
  (await tab.request.get(`${origin}/api/auth/get-session`)).json()

const rpc = async (command, token) =>
  (
    await fetch(`${app.organizer}/api/v1/rpc/${command}`, {
      method: "POST",
      headers: {
        authorization: `Bearer ${token}`,
        "content-type": "application/json",
      },
      body: "{}",
    })
  ).status

/** The PKCE flow of a desktop application with a real loopback listener. */
async function nativeSignIn(name, person) {
  const verifier = randomBytes(32).toString("base64url")
  const state = randomBytes(32).toString("base64url")
  const callback = Promise.withResolvers()
  const listener = createHttpServer((request, response) => {
    callback.resolve(new URL(request.url, "http://127.0.0.1"))
    response.end("Signed in. Return to the application.")
  })
  listener.listen(0, "127.0.0.1")
  await once(listener, "listening")
  try {
    const post = (path, body) =>
      fetch(`${app.organizer}${path}`, {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify(body),
      })
    const started = await post("/api/auth/oidc/native/start", {
      app: name,
      challenge: createHash("sha256").update(verifier).digest("base64url"),
      redirectUri: `http://127.0.0.1:${listener.address().port}/oauth/callback`,
      state,
    })
    assert.equal(started.status, 200)
    const tab = await page()
    await signIn(tab, (await started.json()).browserUrl, person)
    const returned = await Promise.race([
      callback.promise,
      delay(30_000).then(() => {
        throw new Error("the desktop callback did not arrive")
      }),
    ])
    assert.equal(returned.searchParams.get("state"), state)
    const code = returned.searchParams.get("code")
    assert.ok(code, `desktop sign-in failed for ${name}`)
    const exchanged = await post("/api/auth/oidc/native/exchange", {
      app: name,
      code,
      verifier,
    })
    assert.equal(exchanged.status, 200)
    await tab.context().close()
    return (await exchanged.json()).token
  } finally {
    listener.closeAllConnections()
    listener.close()
  }
}

async function createOwner(email) {
  const child = spawn(
    core,
    ["create-owner", "--email", email, "--name", "Synthetic Staff"],
    { env, windowsHide: true, stdio: ["ignore", "pipe", "ignore"] }
  )
  const closed = once(child, "close")
  let output = ""
  for await (const chunk of child.stdout) output += chunk
  assert.equal((await closed)[0], 0)
  return /^Password: (\S+)$/m.exec(output)[1]
}

async function contracts() {
  // Records the cursor before any security event of this run.
  await poll(adapter)

  const attendee = await createPerson("attendee")
  const main = await page()
  await signIn(main, `${app.main}/api/auth/oidc/start`, attendee)
  assert.equal((await session(main, app.main))?.user.email, attendee.email)
  assert.equal(await session(main, app.team), null)
  pass("sign-in through the provider issues an application session")

  await main.getByRole("button", { name: "Sign out" }).first().click()
  await main.waitForURL((url) => url.pathname.endsWith("/logout"), {
    timeout: 30_000,
  })
  assert.equal(await session(main, app.main), null)
  // Without an ID token hint the provider asks which account to end.
  await main.getByRole("button", { name: attendee.email }).first().click()
  await main.waitForURL(`${app.main}/`, { timeout: 30_000 })
  await main.goto(`${app.main}/api/auth/oidc/start`)
  await main.waitForLoadState("networkidle").catch(() => {})
  assert.ok(new URL(main.url()).pathname.endsWith("/loginname"))
  await signIn(main, null, attendee)
  assert.ok(await session(main, app.main))
  pass("sign-out ends the Core session and, after confirmation, the provider's")

  const unverified = await createPerson("unverified", false)
  const fresh = await page()
  const pages = await signIn(
    fresh,
    `${app.main}/api/auth/oidc/start`,
    unverified
  )
  assert.ok(pages.includes("/verify"), "verification was not required")
  assert.equal((await session(fresh, app.main))?.user.email, unverified.email)
  pass("an unverified address must be confirmed by mail before sign-in")

  const organizer = await createPerson("organizer")
  const first = await page()
  await signIn(first, `${app.organizer}/api/auth/oidc/start`, organizer)
  const account = (await session(first, app.organizer))?.user
  assert.equal(account?.email, organizer.email)

  const reset = await page()
  await reset.goto(`${app.organizer}/api/auth/oidc/start`)
  await reset.locator("input[name=loginName]").fill(organizer.email)
  await submit(reset)
  await submit(reset, "Reset Password")
  const replacement = newPassword()
  const code = await mailedCode(organizer.email, "Reset password")
  await reset.locator("input[name=code]").fill(code)
  await reset.locator("input[name=password]").fill(replacement)
  await reset.locator("input[name=confirmPassword]").fill(replacement)
  await submit(reset)
  await signIn(reset, null, organizer, replacement)
  pass("password reset by mail completes at the provider")

  assert.ok(await session(first, app.organizer))
  assert.ok((await poll(adapter)) > 0, "no security event was delivered")
  assert.equal(await session(first, app.organizer), null)
  assert.ok(await session(main, app.main), "another person lost the session")
  pass("the adapter revokes Core sessions after a password change")

  const again = await page()
  await again.goto(`${app.organizer}/api/auth/oidc/start`)
  await again.locator("input[name=loginName]").fill(organizer.email)
  await submit(again)
  await again.locator("input[name=password]").fill(password)
  await again.getByRole("button", { name: "Continue" }).first().click()
  await delay(3_000)
  assert.ok(new URL(again.url()).pathname.endsWith("/password"))
  await signIn(again, null, organizer, replacement)
  assert.equal((await session(again, app.organizer))?.user.id, account.id)
  await poll(adapter)
  assert.ok(await session(again, app.organizer), "a repeated event revoked")
  pass("the old password is refused and repeated events change nothing")

  const staff = await createPerson("staff")
  const temporary = await createOwner(staff.email)
  const activation = await page()
  const activated = await activation.request.post(
    `${app.organizer}/api/auth/oidc/activate`,
    {
      headers: { origin: app.organizer },
      data: { method: "password", email: staff.email, password: temporary },
    }
  )
  assert.equal(activated.status(), 200)
  await signIn(activation, (await activated.json()).authorizationUrl, staff)
  assert.ok(activation.url().endsWith("/sign-in?oidcDesktop=ready"))
  const console_ = await nativeSignIn("console", staff)
  const studio = await nativeSignIn("studio", staff)
  assert.equal(await rpc("whoami", console_), 200)
  assert.equal(await rpc("list_users", console_), 200)
  assert.equal(await rpc("whoami", studio), 200)
  assert.equal(await rpc("list_users", studio), 403)
  pass("existing staff link by proof and sign in to Console and Studio (PKCE)")

  await provider(`/v2/users/${staff.id}/deactivate`, {})
  await poll(adapter)
  assert.equal(await rpc("whoami", console_), 401)
  assert.equal(await rpc("whoami", studio), 401)
  pass("deactivating the provider user ends both desktop sessions")
}

try {
  await startCore()
  browser = await chromium.launch({ channel: "msedge", headless: true })
  await contracts()
} finally {
  await browser?.close()
  for (const server of servers) server.close()
  for (const child of processes.reverse()) {
    if (child.exitCode === null && child.signalCode === null) {
      const stopped = once(child, "exit")
      child.kill()
      await stopped
    }
  }
  await rm(scratch, { recursive: true, force: true, maxRetries: 5 })
}
