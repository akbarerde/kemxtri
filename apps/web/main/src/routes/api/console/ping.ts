import { createFileRoute } from "@tanstack/react-router"
import { requireDevice } from "@/server/console/auth"
import { latestPriceVersion } from "@/server/prices"
import type { Ping } from "@/server/protocol.gen"

export const Route = createFileRoute("/api/console/ping")({
  server: {
    handlers: {
      GET: ({ request }) => {
        requireDevice(request)
        return Response.json(
          {
            server_time_ms: Date.now(),
            price_version: latestPriceVersion(),
          } satisfies Ping,
          { headers: { "Cache-Control": "no-store" } }
        )
      },
    },
  },
})
