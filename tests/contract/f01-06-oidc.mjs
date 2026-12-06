import assert from "node:assert/strict"
import { createHash, generateKeyPairSync, randomBytes, sign } from "node:crypto"
import { createServer, request as httpRequest } from "node:http"
import { spawn } from "node:child_process"
import { once } from "node:events"
import {
  access,
  mkdir,
  mkdtemp,
  readdir,
  readFile,
  realpath,
  rm,
} from "node:fs/promises"
import { tmpdir } from "node:os"
import { dirname, extname, join, resolve } from "node:path"
import { setTimeout as delay } from "node:timers/promises"
import { serveBrowserFixture } from "./f01-06-browser-fixture.mjs"

const idpOnly = process.argv[2] === "--idp-only"
const idpPort = idpOnly ? Number(process.argv[3]) : 0
const tlsPort = idpOnly ? Number(process.argv[4]) : 0
const sharedNetwork = idpOnly && process.argv[5] === "--shared-container"
const db = idpOnly ? null : new URL(process.env.KEMXTRI_F01_06_DATABASE_URL)
const builtApps = process.argv[3] === "--serve-apps"
const interactive = process.argv[3] === "--serve" || builtApps
if (idpOnly) {
  for (const port of [idpPort, tlsPort]) {
    assert.ok(Number.isInteger(port) && port >= 1024 && port <= 65535)
  }
  assert.ok(!sharedNetwork || process.platform === "linux")
  assert.notEqual(idpPort, tlsPort)
} else {
  assert.equal(
    db.hostname,
    "127.0.0.1",
    "use a disposable loopback PostgreSQL database"
  )
}
if (interactive) {
  assert.match(
    db.pathname,
    /^\/f0106_[a-z0-9_]+$/,
    "use a fresh interactive fixture database"
  )
  assert.equal(db.protocol, "postgresql:")
}
assert.ok(process.argv[2], "pass the local Core binary")
const binary = idpOnly ? null : resolve(process.argv[2])
// Change notifications reach Core through the durable outbox, so the smoke runs
// the Worker beside Core as production does.
const workerBinary = idpOnly
  ? null
  : resolve(
      process.env.KEMXTRI_F01_06_WORKER ??
        join(dirname(binary), `kemxtri-core-worker${extname(binary)}`)
    )
if (workerBinary) await access(workerBinary)
const tempRoot = await realpath(tmpdir())
const scratch = idpOnly
  ? null
  : await mkdtemp(join(tempRoot, "kemxtri-f0106-http-"))
if (scratch) assert.equal(dirname(scratch), tempRoot)
const mailDirectory = scratch ? join(scratch, "mail") : null
if (mailDirectory) await mkdir(mailDirectory)
const hosts = idpOnly
  ? {
      main: "main.f0106.localhost",
      organizer: "organizer.f0106.localhost",
      team: "team.f0106.localhost",
    }
  : interactive
    ? {
        main: "main.localhost",
        organizer: "127.0.0.1",
        auth: "auth.localhost",
        team: "team.localhost",
      }
    : {
        main: "main.example.test",
        organizer: "localhost",
        auth: "auth.example.test",
        team: "team.example.test",
      }
const idp = createServer()
const portReservation = idpOnly ? null : createServer()
const edge = interactive ? createServer() : null
idp.listen(idpPort, sharedNetwork ? "0.0.0.0" : "127.0.0.1")
portReservation?.listen(0, "127.0.0.1")
edge?.listen(0, "127.0.0.1")
await Promise.all([
  once(idp, "listening"),
  portReservation && once(portReservation, "listening"),
  edge && once(edge, "listening"),
])
const issuer = `http://127.0.0.1:${idp.address().port}`
const port = portReservation?.address().port
const origin = (host) => {
  if (idpOnly) return `https://${host}:${tlsPort}`
  return interactive
    ? `http://${host}:${edge.address().port}`
    : `https://${host}`
}
const organizerHost = () => new URL(origin(hosts.organizer)).host
if (portReservation) await new Promise((done) => portReservation.close(done))

const { publicKey, privateKey } = generateKeyPairSync("rsa", {
  modulusLength: 2048,
})
const jwk = {
  ...publicKey.export({ format: "jwk" }),
  kid: "fixture",
  alg: "RS256",
  use: "sig",
}
const codes = new Map()
let beforeTokenExchange
const organizerIdentity = {
  subject: "synthetic-organizer",
  email: "new-organizer@example.test",
  name: "Synthetic Organizer",
  verified: true,
}
const nativeIdentity = {
  subject: "synthetic-interactive-staff",
  email: "staff@example.test",
  name: "Synthetic Staff",
  verified: true,
}
let identity = {
  ...organizerIdentity,
  verified: idpOnly,
}
const pkce = (value) => createHash("sha256").update(value).digest("base64url")
const opaque = () => randomBytes(32).toString("base64url")
const encode = (value) =>
  Buffer.from(JSON.stringify(value)).toString("base64url")

idp.on("request", async (req, res) => {
  const url = new URL(req.url, issuer)
  const json = (value, status = 200) => {
    res.writeHead(status, { "content-type": "application/json" })
    res.end(JSON.stringify(value))
  }
  switch (url.pathname) {
    case "/.well-known/openid-configuration":
      return json({
        issuer,
        authorization_endpoint: `${issuer}/authorize`,
        token_endpoint: `${issuer}/token`,
        jwks_uri: `${issuer}/keys`,
        response_types_supported: ["code"],
        subject_types_supported: ["public"],
        id_token_signing_alg_values_supported: ["RS256"],
        token_endpoint_auth_methods_supported: ["client_secret_basic", "none"],
      })
    case "/keys":
      return json({ keys: [jwk] })
    case "/authorize": {
      const q = url.searchParams
      if (
        q.get("code_challenge_method") !== "S256" ||
        q.get("prompt") !== "login" ||
        q.get("max_age") !== "0"
      ) {
        return json({ error: "invalid_request" }, 400)
      }
      const redirect = URL.parse(q.get("redirect_uri"))
      if (
        !redirect ||
        !Object.values(hosts).includes(redirect.hostname) ||
        ((interactive || idpOnly) &&
          redirect.origin !== origin(redirect.hostname)) ||
        redirect.pathname !== "/api/auth/oidc/callback"
      ) {
        return json({ error: "invalid_request" }, 400)
      }
      const code = opaque()
      let chosen = identity
      if (interactive || idpOnly) {
        if (q.get("client_id") !== "synthetic-web") chosen = nativeIdentity
        else if (redirect.hostname === hosts.main) {
          chosen = {
            subject: "synthetic-interactive-attendee",
            email: "attendee@example.test",
            name: "Synthetic Attendee",
            verified: true,
          }
        }
      }
      codes.set(code, { params: q, identity: chosen })
      redirect.searchParams.set("code", code)
      redirect.searchParams.set("state", q.get("state"))
      res.writeHead(302, { location: redirect.href })
      return res.end()
    }
    case "/end-session": {
      if (!interactive && !idpOnly) return json({}, 404)
      const client = url.searchParams.get("client_id")
      const next = url.searchParams.get("post_logout_redirect_uri")
      if (!Object.values(hosts).some((host) => next === `${origin(host)}/`)) {
        return json({ error: "invalid_request" }, 400)
      }
      if (
        !["synthetic-web", "synthetic-console", "synthetic-studio"].includes(
          client
        )
      ) {
        return json({ error: "invalid_client" }, 400)
      }
      console.log(`PASS: synthetic end-session reached for ${client}`)
      res.writeHead(303, { location: next })
      return res.end()
    }
    case "/token": {
      let body = ""
      for await (const chunk of req) body += chunk
      const data = new URLSearchParams(body)
      const code = data.get("code")
      const grant = codes.get(code)
      const auth = grant?.params
      const client = auth?.get("client_id")
      const supplied =
        client === "synthetic-web"
          ? req.headers.authorization ===
            `Basic ${Buffer.from("synthetic-web:fixture-secret").toString("base64")}`
          : data.get("client_id") === client
      if (
        !auth ||
        !supplied ||
        data.get("redirect_uri") !== auth.get("redirect_uri") ||
        pkce(data.get("code_verifier") ?? "") !== auth.get("code_challenge")
      ) {
        return json({ error: "invalid_grant" }, 400)
      }
      codes.delete(code)
      await beforeTokenExchange?.()
      const now = Math.floor(Date.now() / 1000)
      const unsigned = `${encode({ alg: "RS256", kid: "fixture", typ: "JWT" })}.${encode(
        {
          iss: grant.identity.claims?.iss ?? issuer,
          sub: grant.identity.subject,
          aud: grant.identity.claims?.aud ?? client,
          nonce: grant.identity.claims?.nonce ?? auth.get("nonce"),
          iat: now,
          exp: now + 300,
          auth_time: now + (grant.identity.clockSkew ?? 0),
          email: grant.identity.email,
          email_verified: grant.identity.verified,
          name: grant.identity.name,
        }
      )}`
      const signature = sign(
        "RSA-SHA256",
        Buffer.from(unsigned),
        privateKey
      ).toString("base64url")
      return json({
        access_token: opaque(),
        token_type: "Bearer",
        id_token: `${unsigned}.${signature}`,
      })
    }
    default:
      return json({}, 404)
  }
})

if (idpOnly) {
  console.log(`READY: fixture issuer ${issuer}`)
  await new Promise((done) => {
    process.once("SIGINT", done)
    process.once("SIGTERM", done)
  })
  idp.closeAllConnections()
  await new Promise((done) => idp.close(done))
  process.exit(0)
}

const legacyMode = process.env.KEMXTRI_F01_06_LEGACY_MODE === "true"
const revocationSecret = opaque()
const env = {
  SystemRoot: process.env.SystemRoot,
  DATABASE_URL: db.href,
  DATA_DIR: scratch,
  HUB_LOCAL_MAIL_DIR: mailDirectory,
  HOST: "127.0.0.1",
  PORT: String(port),
  MARKETPLACE_ORIGIN: origin(hosts.main),
  ORGANIZER_ORIGIN: origin(hosts.organizer),
  TEAM_ORIGIN: origin(hosts.team),
  KEMXTRI_MANAGED_MIGRATIONS: "true",
  TRUST_PROXY: String(!interactive),
  KEMXTRI_SCHEDULE_OWNER: "worker",
  OIDC_ISSUER: issuer,
  OIDC_ALLOW_LOOPBACK_HTTP: "true",
  OIDC_WEB_CLIENT_ID: "synthetic-web",
  OIDC_WEB_CLIENT_SECRET: "fixture-secret",
  OIDC_CONSOLE_CLIENT_ID: "synthetic-console",
  OIDC_STUDIO_CLIENT_ID: "synthetic-studio",
  OIDC_REVOCATION_SECRET: revocationSecret,
  ...(legacyMode ? { OIDC_ALLOW_LEGACY_SESSIONS: "true" } : {}),
  OIDC_END_SESSION_URL: `${issuer}/end-session`,
}
let core
let worker
let fixtureClientIp = "192.0.2.1"

const request = (host, path, init = {}) =>
  new Promise((resolve, reject) => {
    // Connect to loopback while preserving the site Host a reverse proxy delivers.
    const client = httpRequest(
      {
        hostname: "127.0.0.1",
        port,
        path,
        method: init.method,
        headers: { host, "x-client-ip": fixtureClientIp, ...init.headers },
        signal: AbortSignal.timeout(15_000),
      },
      (incoming) => {
        const chunks = []
        incoming.on("data", (chunk) => chunks.push(chunk))
        incoming.on("error", reject)
        incoming.on("end", () => {
          const headers = new Headers()
          for (let i = 0; i < incoming.rawHeaders.length; i += 2) {
            headers.append(incoming.rawHeaders[i], incoming.rawHeaders[i + 1])
          }
          resolve(
            new Response(chunks.length ? Buffer.concat(chunks) : null, {
              status: incoming.statusCode,
              headers,
            })
          )
        })
      }
    )
    client.on("error", reject)
    client.end(init.body)
  })
const cookie = (value) => value.split(";", 1)[0]
const finishLogin = async (
  host,
  authorization,
  browserCookie,
  parallelCookie
) => {
  const provider = await fetch(authorization, {
    redirect: "manual",
    signal: AbortSignal.timeout(15_000),
  })
  const callback = new URL(provider.headers.get("location"))
  const pending = [browserCookie, parallelCookie]
    .filter(Boolean)
    .map(cookie)
    .join("; ")
  // A browser without this flow's cookie, and a repeated callback, return to
  // sign-in without a session.
  const assertRefused = async (headers) => {
    const refused = await request(host, callback.pathname + callback.search, {
      headers,
    })
    assert.equal(refused.status, 303)
    assert.equal(
      refused.headers.get("location"),
      `${host === hosts.organizer ? "/sign-in" : "/"}?oidcError=expired`
    )
    assert.deepEqual(refused.headers.getSetCookie(), [])
  }
  await assertRefused({})
  const finish = await request(host, callback.pathname + callback.search, {
    headers: { cookie: pending },
  })
  assert.equal(finish.status, 303)
  await assertRefused({ cookie: pending })
  return finish
}

const login = async (host) => {
  const start = await request(host, "/api/auth/oidc/start")
  assert.equal(start.status, 303)
  const finish = await finishLogin(
    host,
    start.headers.get("location"),
    start.headers.getSetCookie()[0]
  )
  const issued = finish.headers
    .getSetCookie()
    .find((value) =>
      /^__Host-kemxtri-(organizer|team|marketplace)=/.test(value)
    )
  assert.ok(issued)
  for (const attribute of ["HttpOnly", "Secure", "SameSite=Lax", "Path=/"])
    assert.ok(issued.includes(attribute))
  assert.doesNotMatch(issued, /Domain=/i)
  return issued
}

const post = (host, path, body, headers = {}) =>
  request(host, path, {
    method: "POST",
    headers: { "content-type": "application/json", ...headers },
    body: JSON.stringify(body),
  })

async function logoutDuringWebCallback(currentCookie) {
  const host = hosts.organizer
  const start = await request(host, "/api/auth/oidc/start")
  assert.equal(start.status, 303)
  const flow = cookie(start.headers.getSetCookie()[0])
  const grant = await fetch(start.headers.get("location"), {
    redirect: "manual",
  })
  assert.equal(grant.status, 302)
  const callback = new URL(grant.headers.get("location"))
  const entered = Promise.withResolvers()
  const proceed = Promise.withResolvers()
  beforeTokenExchange = async () => {
    entered.resolve()
    await proceed.promise
  }
  const finishing = request(host, callback.pathname + callback.search, {
    headers: { cookie: flow },
  })
  try {
    await Promise.race([
      entered.promise,
      finishing.then(() => {
        throw new Error("callback finished before the token exchange")
      }),
    ])
    const logout = await request(host, "/api/auth/sign-out", {
      method: "POST",
      headers: {
        origin: `https://${host}`,
        cookie: `${cookie(currentCookie)}; ${flow}`,
      },
    })
    assert.equal(logout.status, 200)
  } finally {
    beforeTokenExchange = undefined
    proceed.resolve()
  }
  const result = await finishing
  assert.equal(
    result.headers.get("location"),
    "/sign-in?oidcError=activation_required"
  )
  assert.equal(
    result.headers
      .getSetCookie()
      .some((value) => value.startsWith("__Host-kemxtri-organizer=")),
    false
  )
}

async function createLegacyOwner(email = "staff@example.test") {
  const owner = spawn(
    binary,
    ["create-owner", "--email", email, "--name", "Synthetic Staff"],
    {
      stdio: ["ignore", "pipe", "ignore"],
      windowsHide: true,
      env,
    }
  )
  const exited = once(owner, "close")
  let output = ""
  for await (const chunk of owner.stdout) output += chunk
  assert.equal((await exited)[0], 0)
  const password = /^Password: (\S+)$/m.exec(output)?.[1]
  assert.ok(password, "legacy fixture did not produce a temporary password")
  return password
}

async function coreCommand(args, options = env) {
  const child = spawn(binary, args, {
    stdio: ["ignore", "ignore", "pipe"],
    windowsHide: true,
    signal: AbortSignal.timeout(30_000),
    env: options,
  })
  const exited = once(child, "close")
  let error = ""
  for await (const chunk of child.stderr) error += chunk
  return { status: (await exited)[0], error }
}

async function assertIncompleteConfigurationFails(key, description, value) {
  const partial = { ...env }
  if (value === undefined) delete partial[key]
  else partial[key] = value
  const result = await coreCommand(["validate-config"], partial)
  assert.notEqual(result.status, 0)
  assert.ok(
    result.error.includes(description),
    `${key} should prevent release validation`
  )
}

async function beginDesktop(app) {
  const host = hosts.organizer
  const state = opaque()
  const verifier = opaque()
  const redirectUri = `http://127.0.0.1:${app === "console" ? 49152 : 49153}/oauth/callback`
  const start = await post(host, "/api/auth/oidc/native/start", {
    app,
    state,
    challenge: pkce(verifier),
    redirectUri,
  })
  assert.equal(start.status, 200)
  const browser = new URL((await start.json()).browserUrl)
  const begin = await request(host, browser.pathname + browser.search)
  assert.equal(begin.status, 303)
  return {
    app,
    state,
    verifier,
    redirectUri,
    authorization: begin.headers.get("location"),
    browserCookie: begin.headers.getSetCookie()[0],
  }
}

async function finishDesktop(flow, parallelCookie) {
  const { app, state, verifier, redirectUri, authorization, browserCookie } =
    flow
  const finish = await finishLogin(
    hosts.organizer,
    authorization,
    browserCookie,
    parallelCookie
  )
  const callback = new URL(finish.headers.get("location"))
  assert.equal(callback.origin + callback.pathname, redirectUri)
  assert.equal(callback.searchParams.get("state"), state)
  const code = callback.searchParams.get("code")
  assert.ok(code, "native callback did not return a code")
  return { app, code, verifier }
}

async function testDesktop(flow, parallelFlow, expectedId, keepActive = false) {
  const host = hosts.organizer
  assert.notEqual(
    flow.browserCookie.split("=")[0],
    parallelFlow.browserCookie.split("=")[0]
  )
  const { app, code, verifier } = await finishDesktop(
    flow,
    parallelFlow.browserCookie
  )
  const exchange = "/api/auth/oidc/native/exchange"
  assert.equal(
    (await post(host, exchange, { app, code, verifier: opaque() })).status,
    401
  )
  const completed = await post(host, exchange, { app, code, verifier })
  assert.equal(completed.status, 200)
  const token = (await completed.json()).token
  assert.equal(
    (await post(host, exchange, { app, code, verifier })).status,
    401
  )
  const headers = { authorization: `Bearer ${token}` }
  const actor = await post(host, "/api/v1/rpc/whoami", {}, headers)
  assert.equal(actor.status, 200)
  assert.equal((await actor.json()).userId, expectedId)
  assert.equal(
    (await post(host, "/api/v1/rpc/list_users", {}, headers)).status,
    app === "console" ? 200 : 403
  )
  assert.equal(
    (
      await post(
        host,
        "/api/auth/activity",
        { app: app === "console" ? "studio" : "console" },
        headers
      )
    ).status,
    401
  )
  assert.equal(
    (await post(host, "/api/auth/activity", { app }, headers)).status,
    204
  )
  if (keepActive) return headers
  const logout = await post(host, "/api/auth/sign-out", {}, headers)
  assert.equal(logout.status, 200)
  const { logoutUrl } = await logout.json()
  assert.equal(
    new URL(logoutUrl).searchParams.get("client_id"),
    `synthetic-${app}`
  )
  const retryLogout = await post(host, "/api/auth/sign-out", {}, headers)
  assert.equal(retryLogout.status, 200)
  assert.equal((await retryLogout.json()).logoutUrl, logoutUrl)
  assert.equal(
    (await post(host, "/api/v1/rpc/whoami", {}, headers)).status,
    401
  )
}

async function startCore(allowLegacy) {
  core = spawn(binary, [], {
    stdio: "ignore",
    windowsHide: true,
    env: { ...env, OIDC_ALLOW_LEGACY_SESSIONS: allowLegacy ? "true" : "" },
  })
  let failedToStart = false
  core.on("error", () => {
    failedToStart = true
  })
  let ready = false
  for (
    let attempt = 0;
    attempt < 80 && core.exitCode === null && !failedToStart;
    attempt++
  ) {
    ready =
      (await request(organizerHost(), "/api/health").catch(() => null))?.ok ===
      true
    if (ready) break
    await delay(250)
  }
  assert.ok(
    ready,
    "Core did not become ready with the synthetic database and provider"
  )
  // Core has applied the migrations, which the Worker requires at startup.
  worker = spawn(workerBinary, [], {
    stdio: "ignore",
    windowsHide: true,
    env,
  })
  worker.on("error", () => {})
}

async function stopProcess(child) {
  if (child?.pid && child.exitCode === null && child.signalCode === null) {
    const stopped = once(child, "exit")
    child.kill()
    await stopped
  }
}

async function stopCore() {
  await stopProcess(worker)
  await stopProcess(core)
}

// The isolated process has no mail provider configuration. Its localhost
// Organizer captures the temporary invite link in the private fixture folder.
async function capturedInvitation() {
  for (let attempt = 0; attempt < 150; attempt++) {
    const name = (await readdir(mailDirectory)).find(
      (file) => file.startsWith("internal-invitation-") && file.endsWith(".txt")
    )
    if (name) {
      const path = join(mailDirectory, name)
      const link = new URL((await readFile(path, "utf8")).trim())
      await rm(path)
      assert.equal(link.pathname, "/reset-password")
      return link.searchParams.get("token")
    }
    await delay(100)
  }
  return null
}

async function testStaffInvitation(headers) {
  const email = "invited@example.test"
  const password = `Synthetic-${opaque()}`
  const invited = await post(
    hosts.organizer,
    "/api/v1/rpc/invite_user",
    { email, name: "Synthetic Invite", role: "staff" },
    headers
  )
  assert.equal(invited.status, 200)
  const invitedId = (await invited.json()).id
  const token = await capturedInvitation()
  assert.ok(token, "fixture invitation did not produce a setup link")
  const origin = { origin: `https://${hosts.organizer}` }
  assert.equal(
    (
      await post(
        hosts.organizer,
        "/api/auth/reset-password",
        { token, newPassword: password },
        origin
      )
    ).status,
    204
  )
  const prior = identity
  identity = { subject: "synthetic-invite", email, verified: true }
  try {
    const activation = await post(
      hosts.organizer,
      "/api/auth/oidc/activate",
      { method: "password", email, password },
      origin
    )
    assert.equal(activation.status, 200)
    const response = await finishLogin(
      hosts.organizer,
      (await activation.json()).authorizationUrl,
      activation.headers.getSetCookie()[0]
    )
    assert.equal(response.headers.get("location"), "/sign-in?oidcDesktop=ready")
    assert.equal(
      response.headers
        .getSetCookie()
        .some((value) => value.startsWith("__Host-kemxtri-organizer=")),
      false
    )
    const staffSession = await login(hosts.team)
    const current = await request(hosts.team, "/api/auth/get-session", {
      headers: { cookie: cookie(staffSession) },
    })
    assert.equal((await current.json()).user.id, invitedId)
    return invitedId
  } finally {
    identity = prior
  }
}

async function testRevokedStream(owner, userId) {
  const host = hosts.organizer
  const handoff = await finishDesktop(await beginDesktop("console"))
  const exchanged = await post(host, "/api/auth/oidc/native/exchange", handoff)
  assert.equal(exchanged.status, 200)
  const stale = { authorization: `Bearer ${(await exchanged.json()).token}` }
  // Let notifications from earlier writes pass before opening the stream.
  await delay(1_500)
  assert.equal(worker.exitCode, null, "the Worker stopped during the smoke")
  const response = await new Promise((resolve, reject) => {
    const input = httpRequest(
      {
        hostname: "127.0.0.1",
        port,
        path: "/api/v1/events",
        headers: { host, ...stale },
        signal: AbortSignal.timeout(8_000),
      },
      resolve
    )
    input.on("error", reject)
    input.end()
  })
  try {
    assert.equal(response.statusCode, 200)
    const stream = response[Symbol.asyncIterator]()
    assert.match(String((await stream.next()).value), /retry:/)
    assert.equal(
      (await post(host, "/api/auth/sign-out", {}, stale)).status,
      200
    )
    assert.equal(
      (
        await post(
          host,
          "/api/v1/rpc/set_user_role",
          { id: userId, role: "staff" },
          owner
        )
      ).status,
      200
    )
    assert.equal(
      (await stream.next()).done,
      true,
      "revoked SSE must end before delivering a topic"
    )
  } finally {
    response.destroy()
  }
}

async function runContracts() {
  await assertIncompleteConfigurationFails(
    "OIDC_WEB_CLIENT_SECRET",
    "OIDC_WEB_CLIENT_SECRET is required for OIDC"
  )
  await assertIncompleteConfigurationFails(
    "OIDC_STUDIO_CLIENT_ID",
    "OIDC_STUDIO_CLIENT_ID is required for OIDC"
  )
  await assertIncompleteConfigurationFails(
    "TEAM_ORIGIN",
    "TEAM_ORIGIN must differ from MARKETPLACE_ORIGIN and ORGANIZER_ORIGIN",
    env.ORGANIZER_ORIGIN
  )
  await assertIncompleteConfigurationFails(
    "TEAM_ORIGIN",
    "OIDC web applications must use different hostnames",
    `${env.ORGANIZER_ORIGIN}:444`
  )
  await assertIncompleteConfigurationFails(
    "TEAM_DOMAIN",
    "TEAM_ORIGIN must match TEAM_DOMAIN",
    hosts.organizer
  )
  await assertIncompleteConfigurationFails(
    "MARKETPLACE_ORIGIN",
    "MARKETPLACE_ORIGIN must use HTTPS outside localhost with OIDC",
    `http://${hosts.main}`
  )
  await assertIncompleteConfigurationFails(
    "OIDC_ALLOW_LEGACY_SESSIONS",
    "OIDC_ALLOW_LEGACY_SESSIONS must be true or empty",
    "false"
  )
  for (const command of ["validate-config", "migrate", "verify-schema"]) {
    const result = await coreCommand([command])
    assert.equal(
      result.status,
      0,
      `Core ${command} failed in the isolated fixture`
    )
  }
  const invalid = { ...env, OIDC_WEB_CLIENT_SECRET: "" }
  const rejectedStartup = await coreCommand([], invalid)
  assert.notEqual(rejectedStartup.status, 0)
  assert.ok(
    rejectedStartup.error.includes(
      "OIDC_WEB_CLIENT_SECRET is required for OIDC"
    )
  )
  await startCore(true)
  const sites = await request(hosts.auth, "/api/sites")
  assert.equal(sites.status, 200)
  assert.deepEqual(await sites.json(), {
    marketplace: env.MARKETPLACE_ORIGIN,
    organizer: env.ORGANIZER_ORIGIN,
    team: env.TEAM_ORIGIN,
  })
  const password = await createLegacyOwner()
  const beforeCutover = await post(hosts.organizer, "/api/auth/sign-in/email", {
    email: "staff@example.test",
    password,
  })
  assert.equal(beforeCutover.status, 200)
  const oldCredential = {
    authorization: `Bearer ${(await beforeCutover.json()).token}`,
  }
  const previous = await post(
    hosts.organizer,
    "/api/v1/rpc/whoami",
    {},
    oldCredential
  )
  assert.equal(previous.status, 200)
  const previousId = (await previous.json()).userId
  const unlinkedEmail = "unlinked-owner@example.test"
  const unlinkedPassword = await createLegacyOwner(unlinkedEmail)
  const unlinkedLogin = await post(hosts.organizer, "/api/auth/sign-in/email", {
    email: unlinkedEmail,
    password: unlinkedPassword,
  })
  assert.equal(unlinkedLogin.status, 200)
  const unlinkedCredential = {
    authorization: `Bearer ${(await unlinkedLogin.json()).token}`,
  }
  if (!legacyMode) {
    await stopCore()
    await startCore(false)
    assert.equal(
      (await post(hosts.organizer, "/api/v1/rpc/whoami", {}, oldCredential))
        .status,
      401
    )
  }
  for (const claims of [
    { iss: "https://untrusted.example.test" },
    { aud: "other-synthetic-client" },
    { nonce: opaque() },
  ]) {
    identity = { ...identity, verified: true, claims }
    const start = await request(hosts.organizer, "/api/auth/oidc/start")
    assert.equal(start.status, 303)
    const invalid = await finishLogin(
      hosts.organizer,
      start.headers.get("location"),
      start.headers.getSetCookie()[0]
    )
    assert.equal(invalid.headers.get("location"), "/sign-in?oidcError=provider")
  }
  identity = { ...identity, verified: false, claims: undefined }
  const unverified = await request(hosts.organizer, "/api/auth/oidc/start")
  assert.equal(unverified.status, 303)
  const denied = await finishLogin(
    hosts.organizer,
    unverified.headers.get("location"),
    unverified.headers.getSetCookie()[0]
  )
  assert.equal(denied.headers.get("location"), "/sign-in?oidcError=provider")
  assert.equal(
    denied.headers
      .getSetCookie()
      .some((value) => value.startsWith("__Host-kemxtri-organizer=")),
    false
  )
  identity = { ...identity, verified: true }
  const organizer = await login(hosts.organizer)
  assert.match(organizer, /Max-Age=28800/)
  const user = (
    await (
      await request(hosts.organizer, "/api/auth/get-session", {
        headers: { cookie: cookie(organizer) },
      })
    ).json()
  ).user
  const team = await login(hosts.team)
  const main = await login(hosts.main)
  assert.match(main, /Max-Age=604800/)
  assert.equal(
    await (
      await request(hosts.team, "/api/auth/get-session", {
        headers: { cookie: cookie(organizer) },
      })
    ).json(),
    null
  )
  assert.equal(
    (
      await (
        await request(hosts.team, "/api/auth/get-session", {
          headers: { cookie: cookie(team) },
        })
      ).json()
    ).user.id,
    user.id
  )
  await logoutDuringWebCallback(organizer)
  assert.equal(
    await (
      await request(hosts.organizer, "/api/auth/get-session", {
        headers: { cookie: cookie(organizer) },
      })
    ).json(),
    null
  )
  assert.equal(
    (
      await (
        await request(hosts.main, "/api/auth/get-session", {
          headers: { cookie: cookie(main) },
        })
      ).json()
    ).user.id,
    user.id
  )
  fixtureClientIp = "192.0.2.2"
  identity = {
    subject: "synthetic-staff",
    email: "staff@example.test",
    name: "Synthetic Staff",
    verified: true,
  }
  const legacy = await post(hosts.organizer, "/api/auth/sign-in/email", {
    email: identity.email,
    password,
  })
  assert.equal(legacy.status, legacyMode ? 200 : 409)
  const activation = await post(
    hosts.organizer,
    "/api/auth/oidc/activate",
    { method: "password", email: identity.email, password },
    { origin: `https://${hosts.organizer}` }
  )
  assert.equal(activation.status, 200)
  const activated = await finishLogin(
    hosts.organizer,
    (await activation.json()).authorizationUrl,
    activation.headers.getSetCookie()[0]
  )
  assert.equal(activated.headers.get("location"), "/sign-in?oidcDesktop=ready")
  assert.equal(
    activated.headers
      .getSetCookie()
      .some((value) => value.startsWith("__Host-kemxtri-organizer=")),
    false
  )
  const staffSession = await login(hosts.team)
  const id = (
    await (
      await request(hosts.team, "/api/auth/get-session", {
        headers: { cookie: cookie(staffSession) },
      })
    ).json()
  ).user.id
  assert.equal(id, previousId)
  assert.equal(
    (await post(hosts.organizer, "/api/v1/rpc/whoami", {}, oldCredential))
      .status,
    401
  )
  const consoleFlow = await beginDesktop("console")
  const studioFlow = await beginDesktop("studio")
  await testDesktop(studioFlow, consoleFlow, id)
  await testDesktop(consoleFlow, studioFlow, id)
  const outstandingConsole = await beginDesktop("console")
  const outstandingStudio = await beginDesktop("studio")
  const active = await testDesktop(
    outstandingConsole,
    outstandingStudio,
    id,
    true
  )
  if (!legacyMode) {
    assert.equal(
      (
        await post(
          hosts.organizer,
          "/api/v1/rpc/set_user_role",
          { id, role: "staff" },
          active
        )
      ).status,
      422
    )
    assert.equal(
      (
        await post(
          hosts.organizer,
          "/api/v1/rpc/set_user_disabled",
          { id, disabled: true },
          active
        )
      ).status,
      422
    )
  }
  await testRevokedStream(active, await testStaffInvitation(active))
  const unredeemed = await finishDesktop(outstandingStudio)
  const callbackInFlight = await beginDesktop("studio")

  const event = {
    issuer,
    subject: identity.subject,
    eventId: "synthetic-reset-1",
  }
  const path = "/api/auth/oidc/revoke"
  assert.equal((await post(hosts.organizer, path, event)).status, 401)
  const adapter = { authorization: `Bearer ${revocationSecret}` }
  assert.equal((await post(hosts.organizer, path, event, adapter)).status, 204)
  assert.equal(
    (await post(hosts.organizer, "/api/v1/rpc/whoami", {}, active)).status,
    401
  )
  assert.equal(
    (await post(hosts.organizer, "/api/auth/oidc/native/exchange", unredeemed))
      .status,
    401
  )
  identity = { ...identity, clockSkew: 30 }
  const interrupted = await finishLogin(
    hosts.organizer,
    callbackInFlight.authorization,
    callbackInFlight.browserCookie
  )
  const destination = new URL(interrupted.headers.get("location"))
  assert.equal(destination.searchParams.get("state"), callbackInFlight.state)
  assert.equal(destination.searchParams.get("error"), "activation_required")
  assert.equal(destination.searchParams.has("code"), false)
  identity = { ...identity, clockSkew: 0 }
  assert.equal(
    await (
      await request(hosts.team, "/api/auth/get-session", {
        headers: { cookie: cookie(staffSession) },
      })
    ).json(),
    null
  )
  await delay(1_100)
  const fresh = await login(hosts.team)
  assert.equal((await post(hosts.organizer, path, event, adapter)).status, 204)
  assert.equal(
    (
      await (
        await request(hosts.team, "/api/auth/get-session", {
          headers: { cookie: cookie(fresh) },
        })
      ).json()
    ).user.id,
    id
  )
  if (!legacyMode) {
    await stopCore()
    await startCore(true)
    const restored = await request(hosts.team, "/api/auth/get-session", {
      headers: { cookie: cookie(fresh) },
    })
    assert.equal((await restored.json()).user.id, previousId)
    assert.equal(
      (await post(hosts.organizer, "/api/v1/rpc/whoami", {}, oldCredential))
        .status,
      401
    )
    assert.equal(
      (
        await post(
          hosts.organizer,
          "/api/v1/rpc/whoami",
          {},
          unlinkedCredential
        )
      ).status,
      401
    )
  }
  // A refused operator command explains itself and exits without a panic.
  // Without managed migrations the command opens more connections, which is
  // where the panic showed.
  const operator = (command, user) =>
    coreCommand([command, user, "fixture-reviewer", "F01-06-smoke"], {
      ...env,
      KEMXTRI_MANAGED_MIGRATIONS: "",
    })
  // The panic this guards against depended on timing, so each runs a few times.
  for (const [command, message] of [
    ["issue-oidc-recovery", "Could not issue recovery code"],
    ["release-oidc-identity", "cannot release its identity"],
    ["unlink-oidc-identity", "no identity to unlink"],
  ]) {
    for (let attempt = 0; attempt < 6; attempt++) {
      const refused = await operator(command, "missing")
      assert.equal(refused.status, 1, `${command} did not fail cleanly`)
      assert.ok(refused.error.includes(message), `${command} lost its reason`)
    }
  }
  assert.equal((await operator("unlink-oidc-identity", id)).status, 0)
  assert.equal(
    await (
      await request(hosts.team, "/api/auth/get-session", {
        headers: { cookie: cookie(fresh) },
      })
    ).json(),
    null
  )
  console.log(
    "PASS: synthetic OIDC cookies, cutover, legacy activation, parallel PKCE, RPC scope, revocation and logout"
  )
}

async function runInteractive() {
  for (const command of ["validate-config", "migrate", "verify-schema"]) {
    const result = await coreCommand([command])
    assert.equal(
      result.status,
      0,
      `Core ${command} failed in the interactive fixture`
    )
  }
  await startCore(false)
  if (process.argv.includes("--prelinked-staff")) {
    console.log(`issuer ${issuer}`)
  } else {
    const password = await createLegacyOwner()
    const host = organizerHost()
    identity = nativeIdentity
    const activation = await post(
      host,
      "/api/auth/oidc/activate",
      { method: "password", email: identity.email, password },
      { origin: origin(hosts.organizer) }
    )
    assert.equal(activation.status, 200)
    const linked = await finishLogin(
      host,
      (await activation.json()).authorizationUrl,
      activation.headers.getSetCookie()[0]
    )
    assert.equal(linked.headers.get("location"), "/sign-in?oidcDesktop=ready")
  }
  identity = organizerIdentity
  await serveBrowserFixture({ edge, port, hosts, origin, scratch, builtApps })
}

try {
  if (interactive) await runInteractive()
  else await runContracts()
} finally {
  await stopCore()
  edge?.closeAllConnections()
  if (edge) await new Promise((done) => edge.close(done))
  await new Promise((done) => idp.close(done))
  await rm(scratch, { recursive: true, force: true })
}
