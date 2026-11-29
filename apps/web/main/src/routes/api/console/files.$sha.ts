import { createFileRoute } from "@tanstack/react-router"
import { fileResponse } from "@/server/archives"
import { requireDevice } from "@/server/console/auth"

export const Route = createFileRoute("/api/console/files/$sha")({
  server: {
    handlers: {
      GET: ({ request, params }) => {
        requireDevice(request)
        return fileResponse(params.sha)
      },
    },
  },
})
