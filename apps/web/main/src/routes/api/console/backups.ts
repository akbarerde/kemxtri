import { createFileRoute } from "@tanstack/react-router"
import { listBackups } from "@/server/archives"
import { requireDevice } from "@/server/console/auth"

export const Route = createFileRoute("/api/console/backups")({
  server: {
    handlers: {
      GET: ({ request }) => {
        requireDevice(request)
        return Response.json(listBackups(), {
          headers: { "Cache-Control": "no-store" },
        })
      },
    },
  },
})
