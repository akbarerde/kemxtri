// Polls the Zitadel Events API and revokes Core sessions after security events.
// Zitadel v4 does not retry event webhooks, so a persisted cursor is the
// delivery guarantee: it only advances after Core has accepted every event.
import { readFile, rename, writeFile } from "node:fs/promises"
import { setTimeout as delay } from "node:timers/promises"
import { pathToFileURL } from "node:url"

// Logout events are deliberately absent: signing out of one application must
// not end the sessions of the others.
export const eventTypes = [
  "user.human.password.changed",
  "user.deactivated",
  "user.locked",
  "user.removed",
  "user.human.externalidp.removed",
  "user.human.externalidp.cascade.removed",
  "user.human.passwordless.token.removed",
]
// The Events API returns at most 1000 events and has no offset within a time.
const pageSize = 1000
const overlapMs = 60_000

export function readConfig(env) {
  const required = (name) => {
    if (!env[name]) throw new Error(`${name} is required`)
    return env[name]
  }
  const endpoint = (name) => {
    const url = new URL(required(name))
    const local = env.ADAPTER_ALLOW_LOOPBACK_HTTP === "true"
    const loopback = ["127.0.0.1", "localhost"].includes(url.hostname)
    if (
      url.protocol !== "https:" &&
      !(local && url.protocol === "http:" && loopback)
    ) {
      throw new Error(`${name} must use HTTPS`)
    }
    return url.href.replace(/\/$/, "")
  }
  const seconds = Number(env.ADAPTER_POLL_SECONDS || 5)
  if (!(seconds >= 1 && seconds <= 60)) {
    throw new Error("ADAPTER_POLL_SECONDS must be between 1 and 60")
  }
  return {
    zitadel: endpoint("ZITADEL_URL"),
    core: endpoint("CORE_URL"),
    issuer: required("OIDC_ISSUER"),
    tokenFile: required("ZITADEL_TOKEN_FILE"),
    secretFile: required("OIDC_REVOCATION_SECRET_FILE"),
    stateFile: required("ADAPTER_STATE_FILE"),
    pollMs: seconds * 1000,
  }
}

async function loadCursor(config, now) {
  try {
    const { cursor } = JSON.parse(await readFile(config.stateFile, "utf8"))
    if (Number.isNaN(Date.parse(cursor))) throw new Error("Invalid cursor")
    return cursor
  } catch (error) {
    // A damaged state file must stop the adapter instead of skipping events.
    if (error.code !== "ENOENT") throw error
    return new Date(now - overlapMs).toISOString()
  }
}

async function saveState(config, state) {
  const pending = `${config.stateFile}.tmp`
  await writeFile(pending, JSON.stringify(state), { mode: 0o600 })
  await rename(pending, config.stateFile)
}

async function postJson(url, token, body, expected) {
  const response = await fetch(url, {
    method: "POST",
    headers: {
      authorization: `Bearer ${token}`,
      "content-type": "application/json",
    },
    body: JSON.stringify(body),
    redirect: "error",
    signal: AbortSignal.timeout(10_000),
  })
  if (response.status !== expected) {
    await response.body?.cancel()
    throw new Error(`${new URL(url).pathname} returned ${response.status}`)
  }
  return response
}

/** Deliver every matching event since the cursor. Returns the number sent. */
export async function poll(config, now = Date.now()) {
  const token = (await readFile(config.tokenFile, "utf8")).trim()
  const secret = (await readFile(config.secretFile, "utf8")).trim()
  let cursor = await loadCursor(config, now)
  // Re-read a window behind the cursor for late commits. Core ignores repeats.
  let from = new Date(Date.parse(cursor) - overlapMs).toISOString()
  let sent = 0
  for (;;) {
    const response = await postJson(
      `${config.zitadel}/admin/v1/events/_search`,
      token,
      { asc: true, limit: pageSize, event_types: eventTypes, from },
      200
    )
    const events = (await response.json()).events ?? []
    for (const event of events) {
      const type = event.type?.type
      const subject = event.aggregate?.id
      const created = event.creationDate
      if (!eventTypes.includes(type) || !subject || !event.sequence) {
        throw new Error("Unexpected event shape from the Events API")
      }
      if (Number.isNaN(Date.parse(created))) {
        throw new Error("Event without a creation date")
      }
      const done = await postJson(
        `${config.core}/api/auth/oidc/revoke`,
        secret,
        {
          issuer: config.issuer,
          subject,
          // Sequences count per user and repeat after a provider restore.
          // The time keeps a repeated number from looking already applied.
          eventId: `${subject}:${type}:${event.sequence}:${created}`,
        },
        204
      )
      await done.body?.cancel()
      sent++
      if (Date.parse(created) > Date.parse(cursor)) cursor = created
    }
    if (events.length < pageSize) break
    // Events written together share a time. Start just before the last one so a
    // page boundary cannot skip its neighbours; Core ignores the repeats.
    const next = Date.parse(events.at(-1).creationDate) - 1
    if (next <= Date.parse(from)) {
      throw new Error(
        `Event page did not advance at ${events.at(-1).creationDate}`
      )
    }
    from = new Date(next).toISOString()
  }
  await saveState(config, { cursor, checkedAt: new Date(now).toISOString() })
  return sent
}

async function healthy(config) {
  const { checkedAt } = JSON.parse(await readFile(config.stateFile, "utf8"))
  return Date.now() - Date.parse(checkedAt) < 5 * 60_000
}

async function main() {
  const config = readConfig(process.env)
  if (process.argv.includes("--health")) {
    process.exitCode = (await healthy(config).catch(() => false)) ? 0 : 1
    return
  }
  let stopping = false
  const stop = new AbortController()
  for (const signal of ["SIGINT", "SIGTERM"]) {
    process.once(signal, () => {
      stopping = true
      stop.abort()
    })
  }
  while (!stopping) {
    try {
      await poll(config)
    } catch (error) {
      // Messages carry paths and status codes only, never tokens or subjects.
      console.error(`revocation poll failed: ${error.message}`)
    }
    if (process.argv.includes("--once")) break
    await delay(config.pollMs, undefined, { signal: stop.signal }).catch(
      () => undefined
    )
  }
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  await main()
}
