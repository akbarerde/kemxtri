import { createFileRoute } from "@tanstack/react-router"
import { z } from "zod"
import { requireDevice } from "@/server/console/auth"
import { engine, EngineError } from "@/server/engine"
import { latestPriceTable, publishPrices } from "@/server/prices"

const u32 = z.number().int().min(0).max(0xffff_ffff)
const publication = z.object({
  table: z.object({
    version: u32.min(1),
    materials: z.array(
      z.object({
        name: z.string(),
        tiers: z.array(z.object({ minQty: u32, priceRp: u32 })),
        minimumQty: u32,
        gramsPer100: u32,
      })
    ),
    qrRp: u32,
    numberRp: u32,
    taxRateBp: u32.nullable(),
    leadDays: u32,
    quoteAbove: u32,
    publishedAtMs: z.number(),
  }),
})

export const Route = createFileRoute("/api/console/prices")({
  server: {
    handlers: {
      POST: async ({ request }) => {
        requireDevice(request)
        const input = publication.safeParse(
          await request.json().catch(() => null)
        )
        if (!input.success) {
          return Response.json(
            { key: "error.portal.invalidRequest", params: {} },
            { status: 422 }
          )
        }
        const { table } = input.data
        const latest = latestPriceTable()
        if (latest && table.version <= latest.version) {
          // A retry of the latest version is fine. Anything else comes from a Console
          // that is behind the server and must renumber before publishing.
          if (
            table.version === latest.version &&
            table.publishedAtMs === latest.publishedAtMs
          ) {
            return new Response(null, { status: 204 })
          }
          return Response.json(
            {
              key: "error.portal.priceVersionStale",
              params: { version: latest.version },
            },
            { status: 409 }
          )
        }
        try {
          await engine("/price/check", table)
        } catch (error) {
          if (!(error instanceof EngineError)) throw error
          return Response.json(
            { key: error.key, params: error.params },
            { status: error.status }
          )
        }
        publishPrices(table)
        return new Response(null, { status: 204 })
      },
    },
  },
})
