import assert from "node:assert/strict"
import { createRequire } from "node:module"
import { fileURLToPath, pathToFileURL } from "node:url"
import test from "node:test"

const app = new URL("../../apps/native/console/", import.meta.url)
const require = createRequire(new URL("package.json", app))
const { createServer } = await import(pathToFileURL(require.resolve("vite")))

test("Console retains the write key until it can read the created item", async (t) => {
  const server = await createServer({
    root: fileURLToPath(app),
    configFile: false,
    optimizeDeps: { noDiscovery: true, include: [] },
    server: { middlewareMode: true, watch: null, ws: false },
  })
  t.after(() => server.close())
  const { configure } = await server.ssrLoadModule("/@id/@workspace/api-client")
  const { createItem } = await server.ssrLoadModule(
    "/src/features/inventory/create-item.ts"
  )

  const jsonHeaders = { "content-type": "application/json" }
  const partialResponses = {
    empty: () =>
      new Response("", {
        status: 201,
        headers: { ...jsonHeaders, "content-length": "0" },
      }),
    truncated: () =>
      new Response('{"id":', { status: 201, headers: jsonHeaders }),
    interrupted: () =>
      new Response(
        new ReadableStream({
          start(controller) {
            controller.error(
              new Error("Synthetic interruption after HTTP headers")
            )
          },
        }),
        { status: 201, headers: jsonHeaders }
      ),
    "legacy RPC returns null": () => Response.json(null, { status: 200 }),
  }
  for (const [label, firstResponse] of Object.entries(partialResponses)) {
    await t.test(label, async () => {
      const keys = []
      const legacy = label === "legacy RPC returns null"
      const corePath = "/v1/admin/inventory/items"
      const rpcPath = "/api/v1/rpc/add_inventory_item"
      const paths = []
      const input = {
        code: `F0104-RETRY-${label}`,
        name: "Synthetic retry item",
        category: "Material",
        specifications: "",
        uom: "pcs",
        minStock: 0,
      }
      const item = {
        ...input,
        id: "00000000-0000-4000-8000-000000000001",
        available: 0,
        avgCost: 0,
        onHand: 0,
        reserved: 0,
        stockValue: 0,
        createdAtMs: 1,
        updatedAtMs: 1,
        version: 1,
      }
      configure({
        baseUrl: "http://127.0.0.1:1",
        deviceId: "f01-04-retry",
        getToken: () => "synthetic",
        onSignedOut: () => assert.fail("Unexpected sign-out"),
        fetch: async (request, init) => {
          const url = new URL(
            request instanceof Request ? request.url : request
          )
          assert.equal(url.origin, "http://127.0.0.1:1")
          paths.push(url.pathname)
          keys.push(new Headers(init.headers).get("idempotency-key"))
          if (legacy && paths.length === 1)
            return new Response(null, { status: 404 })
          return paths.length === (legacy ? 2 : 1)
            ? firstResponse()
            : Response.json(item, { status: legacy ? 200 : 201 })
        },
      })
      await assert.rejects(() => createItem(input), {
        text: { key: "error.offline", params: {} },
      })
      assert.deepEqual((await createItem(input)).item, item)
      assert.match(keys[0], /^[0-9a-f-]{36}$/)
      assert.deepEqual(
        paths,
        legacy ? [corePath, rpcPath, rpcPath] : [corePath, corePath]
      )
      assert.deepEqual(
        keys,
        paths.map(() => keys[0])
      )
    })
  }
})
