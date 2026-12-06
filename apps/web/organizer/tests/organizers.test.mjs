import assert from "node:assert/strict"
import { test } from "node:test"
import {
  OrganizerContextError,
  canEditApplication,
  listOrganizers,
  operationKeys,
  parseContexts,
  selectContext,
  startOrganizer,
} from "../src/lib/organizers.ts"

const A = "a2100000-0000-4000-8000-0000000000a1"
const B = "a2100000-0000-4000-8000-0000000000b2"
const APP_A = "a2100000-0000-4000-8000-0000000000c3"
const grants = [
  "organizers.applications.read",
  "organizers.applications.write",
  "organizers.profiles.read",
  "organizers.profiles.write",
]
const owner = {
  organizerId: A,
  kind: "personal",
  role: "owner",
  applicationId: APP_A,
  status: "approved",
  permissions: grants,
}
const legacy = {
  organizerId: B,
  kind: null,
  role: "staff",
  applicationId: null,
  status: null,
  permissions: [],
}
const json = (body, status = 200) =>
  new Response(JSON.stringify(body), { status })

test("contexts keep each organizer's own kind, role and status", () => {
  const contexts = parseContexts({ organizers: [owner, legacy] })
  assert.deepEqual(contexts, [owner, legacy])
  assert.equal(canEditApplication(contexts[0]), true)
  assert.equal(canEditApplication(contexts[1]), false)
  assert.equal(
    canEditApplication({
      ...owner,
      permissions: ["organizers.applications.read"],
    }),
    false
  )
})

test("a malformed answer is a failed request, never a partial list", () => {
  const broken = [
    null,
    [],
    {},
    { organizers: [{ ...owner, organizerId: "not-a-uuid" }] },
    { organizers: [{ ...owner, status: "unknown" }] },
    { organizers: [{ ...owner, kind: "company" }] },
    { organizers: [{ ...owner, role: "admin" }] },
    { organizers: [{ ...owner, applicationId: null }] },
    { organizers: [{ ...owner, permissions: [1] }] },
    { organizers: [owner, owner] },
  ]
  for (const body of broken) {
    assert.throws(() => parseContexts(body), OrganizerContextError)
  }
})

test("selection never falls back to another tenant", () => {
  const contexts = parseContexts({ organizers: [owner, legacy] })
  assert.equal(selectContext(contexts, B)?.organizerId, B)
  assert.equal(
    selectContext(contexts, "00000000-0000-4000-8000-000000000000"),
    undefined
  )
  assert.equal(selectContext(contexts), undefined)
  assert.equal(selectContext([contexts[0]])?.organizerId, A)
  assert.equal(selectContext([], A), undefined)
})

test("listing and starting use the same-origin Core routes", async () => {
  const calls = []
  const send = async (url, init) => {
    calls.push({ url, method: init?.method ?? "GET", init })
    if (init?.method === "POST") {
      return json(
        {
          organizerId: A,
          applicationId: APP_A,
          kind: "personal",
          status: "draft",
        },
        201
      )
    }
    return json({ organizers: [owner] })
  }
  assert.equal((await listOrganizers(send)).length, 1)
  const draft = await startOrganizer("personal", "key-1", send)
  assert.deepEqual(draft, {
    organizerId: A,
    applicationId: APP_A,
    kind: "personal",
    status: "draft",
  })
  const post = calls[1].init
  assert.equal(calls[1].url, "/api/v1/organizers")
  assert.equal(post.headers["Idempotency-Key"], "key-1")
  assert.equal(post.body, JSON.stringify({ kind: "personal" }))
  assert.equal(post.credentials, "same-origin")
  assert.equal(post.redirect, "error")
})

test("a refusal or a mismatched draft is an error", async () => {
  await assert.rejects(
    listOrganizers(async () => json({}, 401)),
    (error) => error instanceof OrganizerContextError && error.status === 401
  )
  await assert.rejects(
    startOrganizer("organization", "key", async () =>
      json(
        {
          organizerId: A,
          applicationId: APP_A,
          kind: "personal",
          status: "draft",
        },
        201
      )
    ),
    OrganizerContextError
  )
})

test("a retry reuses the key until the draft exists", () => {
  let count = 0
  const keys = operationKeys(() => `key-${++count}`)
  assert.equal(keys.keyFor("personal"), "key-1")
  assert.equal(keys.keyFor("personal"), "key-1")
  assert.equal(keys.keyFor("organization"), "key-2")
  keys.done("personal")
  assert.equal(keys.keyFor("personal"), "key-3")
})
