import assert from "node:assert/strict"
import { test } from "node:test"
import {
  PublicActivityError,
  formatMoment,
  formatPrice,
  getActivity,
  listActivities,
  parseActivity,
} from "../src/activities-api.ts"

const ID = "a2500000-0000-4000-8000-0000000000b2"
const body = {
  id: ID,
  name: "Synthetic Festival",
  description: "Line one\nLine two",
  location: "Kota Fixture",
  venue: "Hall A",
  schedule: {
    startsAt: "2030-01-01T17:30:00Z",
    startsLocal: "2030-01-02T00:30:00",
    endsAt: null,
    endsLocal: null,
    timeZone: "Asia/Jakarta",
  },
  media: { profile: false, banner: true },
  tickets: [
    {
      name: "Regular",
      priceIdr: 150000,
      saleStart: "2029-12-01T03:00:00Z",
      saleEnd: "2029-12-31T16:59:00Z",
      onSale: true,
    },
  ],
}

test("a public Activity is read strictly and exposes no organizer or stock fields", () => {
  const read = parseActivity({ ...body, organizerId: "leak", revision: 9 })
  assert.equal(read.name, "Synthetic Festival")
  assert.equal("organizerId" in read, false)
  assert.equal("revision" in read, false)
  assert.equal("quantity" in read.tickets[0], false)
  for (const broken of [
    { ...body, id: "x" },
    { ...body, schedule: null },
    { ...body, tickets: "none" },
    { ...body, tickets: [{ ...body.tickets[0], priceIdr: 1.5 }] },
    { ...body, tickets: [{ ...body.tickets[0], onSale: "yes" }] },
  ]) {
    assert.throws(() => parseActivity(broken), PublicActivityError)
  }
})

test("not-found stays a 404 and a bad id never reaches the network", async () => {
  let calls = 0
  const send = async () => {
    calls += 1
    return new Response("", { status: 404 })
  }
  await assert.rejects(getActivity("../etc", send), (e) => e.status === 404)
  assert.equal(calls, 0)
  await assert.rejects(getActivity(ID, send), (e) => e.status === 404)
  assert.equal(calls, 1)
  const ok = async () => new Response(JSON.stringify({ activities: [body] }))
  assert.equal((await listActivities(ok)).length, 1)
})

test("times name the Activity's zone and prices are rupiah", () => {
  const text = formatMoment("2030-01-01T17:30:00Z", "Asia/Jakarta", "en-ID")
  assert.match(text, /2 January 2030|January 2, 2030/)
  assert.match(text, /00\.30|12:30|00:30/)
  assert.match(text, /GMT\+7|WIB/)
  assert.match(formatPrice(150000, "id-ID"), /150\.000/)
})
