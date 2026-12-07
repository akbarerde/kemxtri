import assert from "node:assert/strict"
import { test } from "node:test"
import { fileURLToPath } from "node:url"
import { createServer } from "vite"
import {
  ActivityRequestError,
  canManageActivities,
  createActivity,
  formFrom,
  instantInZone,
  operationKey,
  publishActivity,
  parseDetail,
  parseList,
  requestFrom,
} from "../src/lib/activities.ts"

const ORG = "a2500000-0000-4000-8000-0000000000a1"
const ACT = "a2500000-0000-4000-8000-0000000000b2"

const detail = {
  id: ACT,
  organizerId: ORG,
  status: "draft",
  visibility: "private",
  name: "Synthetic Festival",
  description: "",
  location: "Kota Fixture",
  venue: "",
  schedule: {
    startsAt: "2030-01-01T17:30:00Z",
    startsLocal: "2030-01-02T00:30:00",
    endsAt: null,
    endsLocal: null,
    timeZone: "Asia/Jakarta",
  },
  media: { profile: false, banner: true },
  revision: 3,
  tickets: [
    {
      name: "Regular",
      priceIdr: 150000,
      quantity: 100,
      saleStart: "2029-12-01T03:00:00Z",
      saleEnd: "2029-12-31T16:59:00Z",
    },
  ],
  can: { edit: true, publish: false, changeVisibility: false, approved: false },
  publishBlockers: ["approvalRequired"],
}

test("Core answers are read strictly, so a malformed body never reaches the page", () => {
  const read = parseDetail(detail)
  assert.equal(read.revision, 3)
  assert.equal(read.tickets[0].priceIdr, 150000)
  assert.deepEqual(parseList({ activities: [detail] }).length, 1)
  for (const broken of [
    { ...detail, id: "not-a-uuid" },
    { ...detail, status: "deleted" },
    { ...detail, visibility: "friends" },
    { ...detail, revision: 1.5 },
    { ...detail, media: null },
    { ...detail, can: { edit: "yes" } },
    { ...detail, tickets: [{ ...detail.tickets[0], priceIdr: "150000" }] },
    { ...detail, publishBlockers: [1] },
  ]) {
    assert.throws(() => parseDetail(broken), ActivityRequestError)
  }
  assert.throws(() => parseList({}), ActivityRequestError)
  assert.throws(() => parseList([]), ActivityRequestError)
})

test("an untouched ticket window is sent back as the stored instants", () => {
  const form = formFrom(parseDetail(detail))
  assert.equal(form.timeZone, "Asia/Jakarta")
  assert.equal(form.start, "2030-01-02T00:30")
  assert.equal(form.tickets[0].saleStart, "2029-12-01T10:00")
  const sent = requestFrom(form, 3)
  assert.equal(sent.body.revision, 3)
  assert.equal(sent.body.tickets[0].saleStart, "2029-12-01T03:00:00Z")
  assert.equal(sent.body.tickets[0].saleEnd, "2029-12-31T16:59:00Z")
  assert.deepEqual(sent.body.schedule, {
    start: "2030-01-01T17:30:00Z",
    end: null,
    timeZone: "Asia/Jakarta",
  })
  // An edited value is sent as the wall time the organizer typed.
  form.tickets[0].saleStart = "2029-12-02T09:00"
  assert.equal(
    requestFrom(form, 3).body.tickets[0].saleStart,
    "2029-12-02T09:00"
  )
})

test("the form reports what is wrong before anything is sent", () => {
  const base = formFrom(parseDetail(detail))
  const issue = (change) => requestFrom({ ...base, ...change }, 1).issue
  assert.equal(issue({ start: "", end: "2030-01-03T00:00" }), "start")
  assert.equal(issue({ timeZone: " " }), "timeZone")
  assert.equal(issue({ end: "2030-01-01T00:00" }), "end")
  const ticket = (change) =>
    issue({ tickets: [{ ...base.tickets[0], ...change }] })
  assert.equal(ticket({ name: "  " }), "ticketName")
  assert.equal(ticket({ priceIdr: "-1" }), "ticketPrice")
  assert.equal(ticket({ priceIdr: "1.5" }), "ticketPrice")
  assert.equal(ticket({ quantity: "" }), "ticketQuantity")
  assert.equal(ticket({ saleEnd: base.tickets[0].saleStart }), "ticketWindow")
  assert.equal(
    requestFrom({ ...base, start: "", end: "", tickets: [] }, 1).body.schedule,
    null
  )
})

test("instants are shown in the Activity's own zone", () => {
  assert.equal(
    instantInZone("2030-01-01T17:30:00Z", "Asia/Jakarta"),
    "2030-01-02T00:30"
  )
  assert.equal(
    instantInZone("2030-01-01T17:30:00Z", "Asia/Jayapura"),
    "2030-01-02T02:30"
  )
})

test("a create retry reuses its key until the request succeeds", async () => {
  let n = 0
  const keys = operationKey(() => `key-${++n}`)
  const seen = []
  const send = async (_path, init) => {
    seen.push(init.headers["Idempotency-Key"])
    if (seen.length === 1) return new Response("{}", { status: 503 })
    return new Response(JSON.stringify({ id: ACT }), { status: 201 })
  }
  await assert.rejects(
    createActivity(ORG, "Fest", keys.key(), send),
    ActivityRequestError
  )
  assert.equal(await createActivity(ORG, "Fest", keys.key(), send), ACT)
  assert.deepEqual(seen, ["key-1", "key-1"])
  keys.done()
  assert.equal(keys.key(), "key-2")
  await assert.rejects(
    createActivity("nope", "Fest", "k", send),
    ActivityRequestError
  )
})

test("Activity pages need the read grant of the selected organizer only", () => {
  assert.equal(canManageActivities(["activities.read"]), true)
  assert.equal(canManageActivities(["organizers.profiles.read"]), false)
  assert.equal(canManageActivities([]), false)
})

test("Core error keys map to a message that exists in both languages", async (t) => {
  const server = await createServer({
    root: fileURLToPath(new URL("../", import.meta.url)),
    configFile: false,
    resolve: { tsconfigPaths: true },
    optimizeDeps: { noDiscovery: true, include: [] },
    server: { middlewareMode: true, watch: null, ws: false },
  })
  t.after(() => server.close())
  const { activityErrorKey } = await server.ssrLoadModule(
    "/src/lib/activity-errors.ts"
  )
  // The same module copy as activityErrorKey, so instanceof holds.
  const { ActivityRequestError } = await server.ssrLoadModule(
    "/src/lib/activities.ts"
  )
  const en = (await server.ssrLoadModule("/src/lib/i18n/en.ts")).en
  const id = (await server.ssrLoadModule("/src/lib/i18n/id.ts")).id
  const keys = [
    "error.activities.stale",
    "error.activities.approvalRequired",
    "error.activities.notDraft",
    "error.activities.localTime",
    "error.auth.forbidden",
  ]
  for (const key of keys) {
    const message = activityErrorKey(new ActivityRequestError(409, key))
    assert.notEqual(message, "activities.error.generic", key)
    assert.ok(en[message] && id[message], message)
  }
  assert.equal(
    activityErrorKey(new ActivityRequestError(403)),
    "activities.error.forbidden"
  )
  assert.equal(
    activityErrorKey(new ActivityRequestError(415)),
    "activities.error.mediaUnsupported"
  )
  assert.equal(
    activityErrorKey(new ActivityRequestError(500, "error.unknown")),
    "activities.error.generic"
  )
  assert.equal(activityErrorKey(new Error("x")), "activities.error.generic")
})

test("a DST hour settled with an offset keeps its instant, and tickets need a schedule", () => {
  const settled = {
    ...detail,
    schedule: {
      startsAt: "2030-11-03T06:30:00Z",
      startsLocal: "2030-11-03T01:30:00",
      endsAt: "2030-11-03T08:00:00Z",
      endsLocal: "2030-11-03T03:00:00",
      timeZone: "America/New_York",
    },
    tickets: [],
  }
  const form = formFrom(parseDetail(settled))
  const sent = requestFrom(form, 4).body.schedule
  assert.equal(sent.start, "2030-11-03T06:30:00Z")
  assert.equal(sent.end, "2030-11-03T08:00:00Z")
  // Retyping the value sends the wall time instead.
  form.start = "2030-11-03T02:00"
  assert.equal(requestFrom(form, 4).body.schedule.start, "2030-11-03T02:00")
  const noSchedule = formFrom(parseDetail({ ...detail, schedule: null }))
  assert.equal(requestFrom(noSchedule, 1).issue, "ticketSchedule")
  assert.equal(
    requestFrom({ ...noSchedule, tickets: [] }, 1).body.schedule,
    null
  )
})

test("publishing names the revision the editor showed", async () => {
  let sent
  const send = async (_path, init) => {
    sent = JSON.parse(init.body)
    return new Response(JSON.stringify(detail))
  }
  await publishActivity(ORG, ACT, "public", 3, send)
  assert.deepEqual(sent, { visibility: "public", revision: 3 })
})

test("changing the zone keeps the wall times the organizer sees, not the old instants", () => {
  const form = formFrom(parseDetail(detail))
  form.timeZone = "Asia/Makassar"
  const sent = requestFrom(form, 3).body
  assert.equal(sent.schedule.start, "2030-01-02T00:30")
  assert.equal(sent.tickets[0].saleStart, "2029-12-01T10:00")
  assert.equal(sent.schedule.timeZone, "Asia/Makassar")
})
