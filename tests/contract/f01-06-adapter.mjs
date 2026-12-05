// Revocation adapter against loopback stand-ins for the Events API and Core.
//   node tests/contract/f01-06-adapter.mjs
import assert from "node:assert/strict"
import { once } from "node:events"
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises"
import { createServer } from "node:http"
import { tmpdir } from "node:os"
import { join } from "node:path"
import {
  eventTypes,
  poll,
  readConfig,
} from "../../deploy/idp/revocation-adapter.mjs"

const directory = await mkdtemp(join(tmpdir(), "f0106-adapter-"))
const start = Date.parse("2026-12-06T00:00:00Z")
const at = (seconds) => new Date(start + seconds * 1000).toISOString()
const event = (index, type = "user.human.password.changed") => ({
  type: { type },
  aggregate: { id: `synthetic-${index}` },
  sequence: String(index),
  creationDate: at(index),
})

let events = []
let coreStatus = 204
const searches = []
const revocations = []

const server = createServer(async (request, response) => {
  let text = ""
  for await (const chunk of request) text += chunk
  const body = JSON.parse(text)
  if (request.url === "/admin/v1/events/_search") {
    assert.equal(request.headers.authorization, "Bearer fixture-viewer-token")
    searches.push(body)
    const found = events
      .filter((item) => Date.parse(item.creationDate) > Date.parse(body.from))
      .slice(0, body.limit)
    response.writeHead(200, { "content-type": "application/json" })
    return response.end(JSON.stringify({ events: found }))
  }
  assert.equal(request.url, "/api/auth/oidc/revoke")
  assert.equal(request.headers.authorization, "Bearer fixture-revocation")
  revocations.push(body)
  response.writeHead(coreStatus).end()
})

try {
  server.listen(0, "127.0.0.1")
  await once(server, "listening")
  const origin = `http://127.0.0.1:${server.address().port}`
  await writeFile(join(directory, "token"), "fixture-viewer-token\n")
  await writeFile(join(directory, "secret"), "fixture-revocation\n")
  const env = {
    ZITADEL_URL: origin,
    CORE_URL: origin,
    OIDC_ISSUER: "https://identity.example.test",
    ZITADEL_TOKEN_FILE: join(directory, "token"),
    OIDC_REVOCATION_SECRET_FILE: join(directory, "secret"),
    ADAPTER_STATE_FILE: join(directory, "cursor.json"),
    ADAPTER_ALLOW_LOOPBACK_HTTP: "true",
  }
  assert.throws(
    () => readConfig({ ...env, ADAPTER_ALLOW_LOOPBACK_HTTP: "" }),
    /must use HTTPS/
  )
  assert.throws(
    () => readConfig({ ...env, CORE_URL: "http://core.example.test" }),
    /must use HTTPS/
  )
  assert.throws(
    () => readConfig({ ...env, ADAPTER_POLL_SECONDS: "0" }),
    /between 1 and 60/
  )
  const config = readConfig(env)
  const state = async () =>
    JSON.parse(await readFile(env.ADAPTER_STATE_FILE, "utf8"))

  events = [event(1)]
  assert.equal(await poll(config, start + 2_000), 1)
  assert.deepEqual(searches.at(-1).event_types, eventTypes)
  assert.equal(searches.at(-1).asc, true)
  assert.deepEqual(revocations.at(-1), {
    issuer: env.OIDC_ISSUER,
    subject: "synthetic-1",
    eventId: "synthetic-1:user.human.password.changed:1",
  })
  assert.equal((await state()).cursor, at(1))
  console.log("PASS first poll delivers and records the cursor")

  coreStatus = 503
  events.push(event(3, "user.deactivated"))
  await assert.rejects(poll(config, start + 4_000), /returned 503/)
  assert.equal((await state()).cursor, at(1))
  coreStatus = 204
  assert.equal(await poll(config, start + 5_000), 2)
  assert.equal((await state()).cursor, at(3))
  assert.equal(revocations.at(-1).eventId, "synthetic-3:user.deactivated:3")
  console.log("PASS a refused delivery keeps the cursor and is retried")

  events = Array.from({ length: 450 }, (_, index) => event(index + 100))
  // One transaction's events share a time and straddle the first page boundary.
  for (let index = 197; index < 203; index++) {
    events[index].creationDate = events[197].creationDate
  }
  const before = revocations.length
  await poll(config, start + 600_000)
  const delivered = new Set(
    revocations.slice(before).map((item) => item.subject)
  )
  assert.equal(delivered.size, 450)
  assert.equal((await state()).cursor, at(549))
  console.log("PASS long backlog is delivered across pages")

  events = [event(600, "session.terminated")]
  await assert.rejects(poll(config, start + 700_000), /Unexpected event shape/)
  assert.equal((await state()).cursor, at(549))
  events = [{ ...event(601), creationDate: undefined }]
  server.removeAllListeners("request")
  server.on("request", (request, response) => {
    request.resume()
    response.writeHead(200, { "content-type": "application/json" })
    response.end(JSON.stringify({ events }))
  })
  await assert.rejects(poll(config, start + 700_000), /without a creation date/)
  console.log("PASS unexpected responses stop delivery")

  await writeFile(env.ADAPTER_STATE_FILE, "{")
  await assert.rejects(poll(config, start + 700_000), SyntaxError)
  console.log("PASS damaged state stops the adapter")
} finally {
  server.closeAllConnections()
  server.close()
  await rm(directory, { recursive: true, force: true })
}
