import assert from "node:assert/strict"
import { readFile } from "node:fs/promises"
import { request } from "node:https"

const [certificate, release] = process.argv.slice(2)
const revocationSecret = process.env.KEMXTRI_F01_06_STAGE_REVOCATION_SECRET
assert.ok(certificate && release && revocationSecret)
const ca = await readFile(certificate)
const port = 19443
const issuer = "http://127.0.0.1:19506"
const apps = ["main", "organizer", "auth", "team"]
const origin = (app) => `https://${app}.f0106.localhost:${port}`

const probe = (app, path, { method, headers, body } = {}) =>
  new Promise((resolve, reject) => {
    const hostname = new URL(origin(app)).hostname
    const req = request(
      {
        hostname: "127.0.0.1",
        port,
        servername: hostname,
        path,
        ca,
        headers: { host: `${hostname}:${port}`, ...headers },
        method,
        signal: AbortSignal.timeout(10_000),
      },
      (res) => {
        const chunks = []
        res.on("data", (chunk) => chunks.push(chunk))
        res.on("error", reject)
        res.on("end", () =>
          resolve({
            status: res.statusCode,
            headers: res.headers,
            body: Buffer.concat(chunks).toString(),
          })
        )
      }
    )
    req.on("error", reject)
    req.end(body)
  })

const cookie = (header) => header.split(";", 1)[0]
const getSession = async (app, credential) => {
  const response = await probe(app, "/api/auth/get-session", {
    headers: { cookie: credential },
  })
  assert.equal(response.status, 200)
  return JSON.parse(response.body)
}

async function login(app) {
  const start = await probe(app, "/api/auth/oidc/start")
  assert.equal(start.status, 303)
  const authorization = new URL(start.headers.location)
  assert.equal(authorization.origin, issuer)
  const grant = await fetch(authorization, {
    redirect: "manual",
    signal: AbortSignal.timeout(10_000),
  })
  assert.equal(grant.status, 302)
  const callback = new URL(grant.headers.get("location"))
  assert.equal(callback.origin, origin(app))
  assert.equal(callback.pathname, "/api/auth/oidc/callback")
  const path = (url) => url.pathname + url.search
  const headers = { cookie: cookie(start.headers["set-cookie"][0]) }
  const wrongState = new URL(callback)
  wrongState.searchParams.set("state", "A".repeat(43))
  const assertRefused = async (url, options) => {
    const refused = await probe(app, path(url), options)
    assert.equal(refused.status, 303)
    assert.equal(
      refused.headers.location,
      `${app === "organizer" ? "/sign-in" : "/"}?oidcError=expired`
    )
    assert.equal(refused.headers["set-cookie"], undefined)
  }
  await assertRefused(wrongState, { headers })
  await assertRefused(callback)
  const done = await probe(app, path(callback), { headers })
  assert.equal(done.status, 303)
  await assertRefused(callback, { headers })
  const name = app === "main" ? "marketplace" : app
  const issued = done.headers["set-cookie"]?.find((item) =>
    item.startsWith(`__Host-kemxtri-${name}=`)
  )
  assert.ok(issued, "callback did not issue the app cookie")
  for (const attribute of ["Secure", "HttpOnly", "SameSite=Lax", "Path=/"]) {
    assert.ok(issued.includes(attribute), `missing ${attribute}`)
  }
  assert.ok(!/;\s*Domain=/i.test(issued), "cookie is not host-only")
  return cookie(issued)
}

for (const app of apps) {
  const home = await probe(app, "/")
  assert.equal(home.status, 200)
  assert.equal(home.headers["x-kemxtri-web"], app)
  assert.equal(home.headers["x-kemxtri-edge-release"], release)
  const asset = home.body.match(/\/assets\/[-\w.]+\.js/)?.[0]
  assert.ok(asset, `missing script for ${app}`)
  assert.equal((await probe(app, asset)).status, 200)
  const health = await probe(app, "/api/health")
  assert.equal(health.status, 200)
  assert.equal(health.headers["x-kemxtri-api-release"], release)
  assert.equal(JSON.parse(health.body).ok, true)
}
const sites = await probe("auth", "/api/sites")
assert.equal(sites.status, 200)
assert.deepEqual(JSON.parse(sites.body), {
  marketplace: origin("main"),
  organizer: origin("organizer"),
  team: origin("team"),
})
console.log(
  "PASS: four TLS hosts, frontend assets, candidate build and Auth site discovery"
)

const organizer = await login("organizer")
assert.equal(await getSession("team", organizer), null)
const team = await login("team")
const main = await login("main")
const organizerSession = await getSession("organizer", organizer)
assert.equal((await getSession("team", team)).user.id, organizerSession.user.id)
assert.equal((await getSession("main", main)).user.name, "Synthetic Attendee")
const logout = await probe("organizer", "/api/auth/sign-out", {
  method: "POST",
  headers: { origin: origin("organizer"), cookie: organizer },
})
assert.equal(logout.status, 200)
const endSession = new URL(JSON.parse(logout.body).logoutUrl)
assert.equal(endSession.origin, issuer)
assert.equal((await fetch(endSession, { redirect: "manual" })).status, 303)
assert.equal(await getSession("organizer", organizer), null)
assert.ok(await getSession("team", team))
console.log(
  "PASS: TLS OIDC callback, state and replay checks, host-only cookies and logout"
)

const headers = { "content-type": "application/json" }
const body = JSON.stringify({
  issuer,
  subject: "synthetic-organizer",
  eventId: "fixture-staging-revoke-1",
})
const revoke = (headers) =>
  probe("organizer", "/api/auth/oidc/revoke", { method: "POST", headers, body })
assert.equal((await revoke(headers)).status, 401)
headers.authorization = `Bearer ${revocationSecret}`
for (let attempt = 0; attempt < 2; attempt++) {
  assert.equal((await revoke(headers)).status, 204)
}
assert.equal(await getSession("team", team), null)
assert.ok(await getSession("main", main))
console.log(
  "PASS: authenticated idempotent revocation clears only linked identity sessions"
)
