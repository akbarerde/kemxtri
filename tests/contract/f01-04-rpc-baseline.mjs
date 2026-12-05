import assert from "node:assert/strict"
import { randomBytes } from "node:crypto"
import test from "node:test"

const origin = new URL(process.env.F01_04_ORIGIN ?? "http://127.0.0.1:18084")
const token = process.env.F01_04_TOKEN
const requestId = "f01-04-rpc-baseline"

assert.equal(
  origin.href,
  `${origin.origin}/`,
  "Use an HTTP origin without a path"
)
assert.equal(origin.protocol, "http:")
assert.equal(
  origin.hostname,
  "127.0.0.1",
  "Use a disposable local Hub or Core instance"
)
assert.ok(
  token,
  "Set F01_04_TOKEN to a synthetic internal account's bearer token"
)

async function rpc(command, args, { key, authenticated = true } = {}) {
  const headers = new Headers({
    "content-type": "application/json",
    "x-request-id": requestId,
  })
  if (authenticated) headers.set("authorization", `Bearer ${token}`)
  if (key) headers.set("idempotency-key", key)

  const response = await fetch(new URL(`/api/v1/rpc/${command}`, origin), {
    method: "POST",
    headers,
    body: JSON.stringify(args),
    redirect: "error",
    signal: AbortSignal.timeout(10_000),
  })
  assert.match(
    response.headers.get("content-type") ?? "",
    /^application\/json\b/
  )
  assert.equal(response.headers.get("x-request-id"), null)
  return { status: response.status, body: await response.json() }
}

test("RPC item creation rejects null and missing minStock and replays numeric zero once", async () => {
  const suffix = randomBytes(5).toString("hex").toUpperCase()
  const input = {
    code: `F0104-${suffix}`,
    name: `F01-04 Synthetic Paper ${suffix}`,
    category: `F01-04 Fixture ${suffix}`,
    uom: "sheet",
    specifications: "",
  }
  const category = await rpc("add_inventory_category", {
    input: {
      name: input.category,
      description: "F01-04 replay fixture",
      parent: null,
    },
  })
  assert.equal(category.status, 200)

  const invalidArguments = {
    status: 422,
    body: {
      kind: "Validation",
      field: "args",
      message: "error.rpc.invalidArguments",
      text: { key: "error.rpc.invalidArguments", params: {} },
    },
  }
  assert.deepEqual(
    await rpc("add_inventory_item", { input: { ...input, minStock: null } }),
    invalidArguments
  )
  assert.deepEqual(await rpc("add_inventory_item", { input }), invalidArguments)

  const args = { input: { ...input, minStock: 0 } }
  const unauthorized = await rpc("add_inventory_item", args, {
    authenticated: false,
  })
  assert.equal(unauthorized.status, 401)
  assert.equal(unauthorized.body.kind, "Unauthorized")
  assert.equal(unauthorized.body.text.key, "error.auth.signedOut")

  const key = `f01-04-rpc-${suffix}`
  const created = await rpc("add_inventory_item", args, { key })
  assert.equal(created.status, 200)
  assert.equal(created.body.code, input.code)
  assert.equal(created.body.minStock, 0)
  assert.deepEqual(await rpc("add_inventory_item", args, { key }), created)

  const inventory = await rpc("list_inventory_items", {})
  assert.equal(inventory.status, 200)
  assert.deepEqual(
    inventory.body.filter((item) => item.code === input.code),
    [created.body]
  )
})

test("unknown RPC command and anonymous SSE retain legacy errors", async () => {
  const unknown = await rpc(
    "f01_04_unknown_command",
    {},
    { authenticated: false }
  )
  assert.equal(unknown.status, 404)
  assert.equal(unknown.body.kind, "NotFound")
  assert.equal(unknown.body.text.key, "error.rpc.unknown")

  const events = await fetch(new URL("/api/v1/events", origin), {
    headers: { "x-request-id": requestId },
    redirect: "error",
    signal: AbortSignal.timeout(10_000),
  })
  assert.equal(events.status, 401)
  assert.equal(events.headers.get("x-request-id"), null)
  const body = await events.json()
  assert.equal(body.kind, "Unauthorized")
  assert.equal(body.text.key, "error.auth.signedOut")
})
