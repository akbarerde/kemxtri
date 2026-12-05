import assert from "node:assert/strict"
import { readFile } from "node:fs/promises"
import test from "node:test"

const origin = new URL(process.env.F01_04_ORIGIN)
const token = process.env.F01_04_TOKEN
assert.equal(origin.protocol, "http:")
assert.equal(origin.hostname, "127.0.0.1")
assert.equal(origin.href, `${origin.origin}/`)
assert.ok(token, "Set F01_04_TOKEN to the synthetic owner's bearer token")

async function post(path, input, headers = {}) {
  return fetch(new URL(path, origin), {
    method: "POST",
    headers: { "content-type": "application/json", ...headers },
    body: JSON.stringify(input),
    signal: AbortSignal.timeout(10_000),
    redirect: "error",
  })
}

async function expectProblem(response, status, code) {
  assert.equal(response.status, status)
  assert.equal(response.headers.get("content-type"), "application/problem+json")
  const body = await response.json()
  assert.equal(body.status, status)
  assert.equal(body.code, code)
  assert.equal(body.request_id, response.headers.get("x-request-id"))
  assert.match(body.request_id, /^[0-9a-f-]{36}$/)
  assert.ok(body.type && body.title && body.detail)
  return body
}

test("quote matches the legacy calculation and correlates REST responses", async () => {
  const material = "F01-04 Synthetic Paper"
  const quotePath = "/catalog/wristband-quotes"
  const items = [{ material, quantity: 100, qr: true, number: true }]
  const spec = JSON.parse(
    await readFile(
      new URL("../../contracts/openapi/core.v1.json", import.meta.url),
      "utf8"
    )
  )
  const request =
    spec.paths[quotePath].post.requestBody.content["application/json"].schema
  assert.equal(request.minItems, 1)
  assert.equal(request.maxItems, 20)
  const quantity = spec.components.schemas.PriceItem.properties.quantity
  assert.equal(quantity.minimum, 1)
  assert.equal(quantity.maximum, 100_000)
  const unpublished = await post(`/v1${quotePath}`, items)
  const empty = await expectProblem(unpublished, 404, "products.empty")

  const bearer = { authorization: `Bearer ${token}` }
  const item = await post(
    "/api/v1/rpc/add_inventory_item",
    {
      input: {
        code: "F0104-QUOTE",
        name: material,
        category: "Material",
        uom: "sheet",
        specifications: "",
        minStock: 0,
      },
    },
    bearer
  )
  assert.equal(item.status, 200)
  await item.json()

  const published = await post(
    "/api/v1/rpc/publish_organizer_prices",
    {
      table: {
        version: 0,
        materials: [
          {
            name: material,
            tiers: [
              { minQty: 1, priceRp: 2000 },
              { minQty: 100, priceRp: 1500 },
            ],
            minimumQty: 100,
            gramsPer100: 200,
          },
        ],
        qrRp: 100,
        numberRp: 50,
        taxRateBp: null,
        leadDays: 5,
        quoteAbove: 5000,
        publishedAtMs: 0,
      },
      expectedRevision: null,
    },
    bearer
  )
  assert.equal(published.status, 200)

  const legacy = await post("/api/organizer/quote", items)
  assert.equal(legacy.status, 200)
  const legacyResult = await legacy.json()
  assert.equal(legacyResult.ok, true)
  assert.equal(legacyResult.quote.totalRp, 165_000)

  for (const base of ["/v1", "/api/v1"]) {
    const response = await post(`${base}${quotePath}`, items, {
      "x-request-id": "fixture",
    })
    assert.equal(response.status, 200)
    const requestId = response.headers.get("x-request-id")
    assert.match(requestId ?? "", /^[0-9a-f-]{36}$/)
    assert.notEqual(requestId, empty.request_id)
    assert.deepEqual(await response.json(), legacyResult.quote)
  }

  for (const malformed of [
    [],
    Array(21).fill(items[0]),
    [{ ...items[0], quantity: null }],
  ]) {
    await expectProblem(
      await post(`/v1${quotePath}`, malformed),
      422,
      "error.organizer.invalidRequest"
    )
  }
  for (const quantity of [0, 100_001]) {
    await expectProblem(
      await post(`/v1${quotePath}`, [{ ...items[0], quantity }]),
      422,
      "error.organizer.quantity"
    )
  }
  const belowMinimum = await post(`/api/v1${quotePath}`, [
    { ...items[0], quantity: 1 },
  ])
  const problem = await expectProblem(
    belowMinimum,
    422,
    "error.organizer.belowMinimum"
  )
  assert.deepEqual(problem.params, { item: 0, minimum: 100 })
})
