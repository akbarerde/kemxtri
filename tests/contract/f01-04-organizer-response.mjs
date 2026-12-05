import assert from "node:assert/strict"
import { createRequire } from "node:module"
import { fileURLToPath, pathToFileURL } from "node:url"
import test from "node:test"

const app = new URL("../../apps/web/organizer/", import.meta.url)
const require = createRequire(new URL("package.json", app))
const { createServer } = await import(pathToFileURL(require.resolve("vite")))

test("Organizer reports an incomplete quote as an unavailable estimate", async (t) => {
  const server = await createServer({
    root: fileURLToPath(app),
    configFile: false,
    optimizeDeps: { noDiscovery: true, include: [] },
    server: { middlewareMode: true, watch: null, ws: false },
  })
  t.after(() => server.close())
  const { quote } = await server.ssrLoadModule("/src/lib/organizer.ts")
  const NativeRequest = globalThis.Request
  const requestId = "00000000-0000-4000-8000-000000000001"
  const headers = {
    "content-type": "application/json",
    "x-request-id": requestId,
  }
  t.mock.method(globalThis, "Request", function (input, init) {
    const url =
      typeof input === "string" && input.startsWith("/")
        ? new URL(input, "http://127.0.0.1:1")
        : input
    return new NativeRequest(url, init)
  })

  const expected = {
    lines: [{ amountRp: 0, quantity: 100, unitRp: 0 }],
    shippingRp: 0,
    subtotalRp: 0,
    taxRp: 0,
    totalRp: 0,
    needsQuote: false,
  }
  const input = {
    data: [
      { material: "Synthetic Paper", quantity: 100, qr: false, number: false },
    ],
  }
  const responses = [
    new Response("", { headers }),
    Response.json({ ...expected, totalRp: null }, { headers }),
    Response.json(expected, { headers }),
    Response.json(
      {
        code: "error.organizer.belowMinimum",
        params: { minimum: 200 },
        request_id: requestId,
      },
      {
        status: 422,
        headers: { ...headers, "content-type": "application/problem+json" },
      }
    ),
  ]
  t.mock.method(globalThis, "fetch", async (request) => {
    assert.equal(
      request.url,
      "http://127.0.0.1:1/api/v1/catalog/wristband-quotes"
    )
    assert.equal(request.method, "POST")
    assert.deepEqual(await request.json(), input.data)
    return responses.shift()
  })
  for (const bad of ["empty", "missing total"]) {
    assert.deepEqual(
      await quote(input),
      {
        ok: false,
        key: "error.organizer.engineUnavailable",
        requestId,
        params: {},
      },
      bad
    )
  }
  assert.deepEqual(await quote(input), { ok: true, quote: expected, requestId })
  assert.deepEqual(await quote(input), {
    ok: false,
    key: "error.organizer.belowMinimum",
    requestId,
    params: { minimum: 200 },
  })
  assert.equal(responses.length, 0)
})
