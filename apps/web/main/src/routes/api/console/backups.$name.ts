import { createFileRoute } from "@tanstack/react-router"
import { backupResponse } from "@/server/archives"
import { requireDevice } from "@/server/console/auth"

export const Route = createFileRoute("/api/console/backups/$name")({
  server: {
    handlers: {
      GET: ({ request, params }) => {
        requireDevice(request)
        return backupResponse(params.name)
      },
    },
  },
})
