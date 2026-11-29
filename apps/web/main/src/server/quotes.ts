import { createServerFn } from "@tanstack/react-start"
import { z } from "zod"
import { engine, EngineError } from "./engine"
import { latestPriceTable } from "./prices"
import type { Quote } from "./protocol.gen"

export const getPriceTable = createServerFn().handler(() => latestPriceTable())

export const quote = createServerFn({ method: "POST" })
  .validator(
    z
      .array(
        z.object({
          material: z.string().min(1).max(80),
          quantity: z.number().int().min(1).max(100_000),
          qr: z.boolean(),
          number: z.boolean(),
        })
      )
      .min(1)
      .max(20)
  )
  .handler(async ({ data }) => {
    const table = latestPriceTable()
    if (!table) return { ok: false as const, key: "products.empty", params: {} }
    try {
      return {
        ok: true as const,
        quote: await engine<Quote>("/price", {
          table,
          items: data,
          shippingRp: 0,
        }),
      }
    } catch (error) {
      if (!(error instanceof EngineError)) throw error
      return { ok: false as const, key: error.key, params: error.params }
    }
  })
