import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { readFile } from "node:fs/promises"
import test from "node:test"
import { setTimeout as delay } from "node:timers/promises"

const origin = new URL(process.env.F01_04_ORIGIN)
const token = process.env.F01_04_TOKEN
assert.equal(origin.href, `${origin.origin}/`)
assert.equal(origin.protocol, "http:")
assert.equal(origin.hostname, "127.0.0.1")
assert.ok(token, "A synthetic owner token is required")

const collection = "/v1/admin/inventory/items"
const addRpc = "/api/v1/rpc/add_inventory_item"

function post(path, body, key, authenticated = true) {
  return fetch(new URL(path, origin), {
    method: "POST",
    headers: {
      "content-type": "application/json",
      ...(authenticated && { authorization: `Bearer ${token}` }),
      ...(key && { "idempotency-key": key }),
    },
    body: JSON.stringify(body),
    signal: AbortSignal.timeout(10_000),
    redirect: "error",
  })
}

async function problem(response, status, code, field) {
  assert.equal(response.status, status)
  assert.equal(response.headers.get("content-type"), "application/problem+json")
  const body = await response.json()
  assert.equal(body.status, status)
  assert.equal(body.code, code)
  assert.equal(body.field, field)
  assert.match(body.request_id, /^[0-9a-f-]{36}$/)
  assert.equal(body.request_id, response.headers.get("x-request-id"))
  return body
}

test("inventory contracts preserve validation and replay across Core and RPC", async () => {
  const spec = JSON.parse(
    await readFile(
      new URL("../../contracts/openapi/core.v1.json", import.meta.url),
      "utf8"
    )
  )
  const schema = spec.components.schemas.ItemInput
  assert.ok(schema.required.includes("minStock"))
  assert.equal(schema.properties.minStock.type, "number")
  const keySchema = spec.paths["/admin/inventory/items"].post.parameters.find(
    ({ name }) => name === "Idempotency-Key"
  ).schema
  assert.equal(keySchema.minLength, 1)
  assert.equal(keySchema.maxLength, 100)
  const input = {
    code: "F0104-STOCK",
    name: "F01-04 Warehouse Paper",
    category: "Material",
    specifications: "Synthetic inventory replay",
    uom: "sheet",
    minStock: 0,
  }
  await problem(
    await post(collection, input, randomUUID(), false),
    401,
    "error.auth.signedOut"
  )
  await problem(
    await post(collection, input),
    422,
    "error.rpc.invalidIdempotencyKey",
    "idempotencyKey"
  )
  await problem(
    await post(collection, input, "a".repeat(101)),
    422,
    "error.rpc.invalidIdempotencyKey",
    "idempotencyKey"
  )
  const baselineBad = await post(addRpc, {
    input: { ...input, minStock: null },
  })
  assert.equal(baselineBad.status, 422)
  const { field, text } = await baselineBad.json()
  assert.equal(text.key, "error.rpc.invalidArguments")
  await problem(
    await post(collection, { ...input, minStock: null }, randomUUID()),
    422,
    text.key,
    field
  )
  const { minStock, ...missingMin } = input
  assert.equal(minStock, 0)
  await problem(
    await post(collection, missingMin, randomUUID()),
    422,
    text.key,
    field
  )

  const key = randomUUID()
  const created = await post(collection, input, key)
  assert.equal(created.status, 201)
  const requestId = created.headers.get("x-request-id")
  assert.match(requestId, /^[0-9a-f-]{36}$/)
  const first = await created.json()
  assert.equal(first.minStock, 0)

  const legacyReplay = await post(addRpc, { input }, key)
  assert.equal(legacyReplay.status, 200)
  assert.equal(legacyReplay.headers.get("x-request-id"), null)
  assert.deepEqual(await legacyReplay.json(), first)
  const aliasReplay = await post(
    `/api${collection}`,
    { ...input, expectedVersion: null },
    key
  )
  assert.equal(aliasReplay.status, 201)
  assert.notEqual(aliasReplay.headers.get("x-request-id"), requestId)
  assert.deepEqual(await aliasReplay.json(), first)
  await problem(
    await post(collection, { ...input, minStock: 1 }, key),
    409,
    "error.rpc.idempotencyConflict",
    "idempotencyKey"
  )
  const rpcConflict = await post(
    addRpc,
    { input: { ...input, minStock: 1 } },
    key
  )
  assert.equal(rpcConflict.status, 409)
  assert.equal(rpcConflict.headers.get("x-request-id"), null)
  assert.equal(
    (await rpcConflict.json()).text.key,
    "error.rpc.idempotencyConflict"
  )

  const second = { ...input, code: "F0104-RPC", name: "F01-04 RPC Paper" }
  const secondKey = randomUUID()
  const rpcCreated = await post(addRpc, { input: second }, secondKey)
  assert.equal(rpcCreated.status, 200)
  const restReplay = await post(collection, second, secondKey)
  assert.equal(restReplay.status, 201)
  assert.deepEqual(await restReplay.json(), await rpcCreated.json())
  await problem(
    await post(collection, { ...second, minStock: 1 }, secondKey),
    409,
    "error.rpc.idempotencyConflict",
    "idempotencyKey"
  )

  const badInput = {
    ...input,
    name: "Rejected inventory fixture",
    code: "F0104-NEG",
    minStock: -1,
  }
  const invalid = await post(addRpc, { input: badInput })
  assert.equal(invalid.status, 422)
  const legacyError = await invalid.json()
  const errorKey = randomUUID()
  const firstError = await problem(
    await post(collection, badInput, errorKey),
    422,
    legacyError.text.key,
    "minStock"
  )
  const replayError = await problem(
    await post(collection, badInput, errorKey),
    422,
    legacyError.text.key,
    "minStock"
  )
  assert.notEqual(firstError.request_id, replayError.request_id)
  assert.deepEqual(
    firstError.params.field,
    legacyError.text.params.field.message
  )
  assert.deepEqual(replayError.params, firstError.params)

  const inventory = await post("/api/v1/rpc/list_inventory_items", {})
  assert.equal(inventory.status, 200)
  const rows = await inventory.json()
  assert.deepEqual(
    rows.filter((row) => row.code === input.code),
    [first]
  )
  assert.equal(rows.filter((row) => row.code === second.code).length, 1)
  assert.equal(rows.filter((row) => row.code === badInput.code).length, 0)
})

test("concurrent REST and RPC writes with one key commit and notify once", async () => {
  const subscription = new AbortController()
  const stream = await fetch(new URL("/api/v1/events", origin), {
    headers: { authorization: `Bearer ${token}` },
    signal: AbortSignal.any([subscription.signal, AbortSignal.timeout(10_000)]),
  })
  assert.equal(stream.status, 200)
  assert.match(stream.headers.get("content-type"), /^text\/event-stream/)
  let events = ""
  const received = (async () => {
    try {
      for await (const chunk of stream.body.pipeThrough(
        new TextDecoderStream()
      )) {
        events += chunk
      }
    } catch (error) {
      if (!subscription.signal.aborted) throw error
    }
  })()
  try {
    const fields = {
      category: "Material",
      specifications: "",
      uom: "sheet",
      minStock: 0,
    }
    const rest = {
      ...fields,
      code: "F0104-RACE-REST",
      name: "REST fixture race",
    }
    const rpc = { ...fields, code: "F0104-RACE-RPC", name: "RPC fixture race" }
    const key = randomUUID()
    const [restResponse, rpcResponse] = await Promise.all([
      post(collection, rest, key),
      post(addRpc, { input: rpc }, key),
    ])
    const winner = restResponse.status === 201 ? rest : rpc
    if (winner === rest) {
      assert.equal((await restResponse.json()).code, rest.code)
      assert.equal(rpcResponse.status, 409)
      assert.equal(
        (await rpcResponse.json()).text.key,
        "error.rpc.idempotencyConflict"
      )
    } else {
      await problem(
        restResponse,
        409,
        "error.rpc.idempotencyConflict",
        "idempotencyKey"
      )
      assert.equal(rpcResponse.status, 200)
      assert.equal((await rpcResponse.json()).code, rpc.code)
    }
    const inventory = await post("/api/v1/rpc/list_inventory_items", {})
    assert.equal(inventory.status, 200)
    assert.deepEqual(
      (await inventory.json())
        .map((row) => row.code)
        .filter((code) => code.startsWith("F0104-RACE-")),
      [winner.code]
    )
    const count = () =>
      [...events.matchAll(/^data: \{"topic":"inventory"\}$/gm)].length
    for (let waits = 0; count() === 0 && waits < 40; waits++) await delay(25)
    await delay(200)
    assert.equal(count(), 1)
  } finally {
    subscription.abort()
    await received
  }
})
