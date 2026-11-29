import { createFileRoute } from "@tanstack/react-router"
import { isSha256, listFiles } from "@/server/archives"
import { requireDevice } from "@/server/console/auth"

export const Route = createFileRoute("/api/console/files")({
  server: {
    handlers: {
      GET: ({ request }) => {
        requireDevice(request)
        const after = new URL(request.url).searchParams.get("after") ?? ""
        if (after && !isSha256(after))
          return Response.json({ error: "cursor" }, { status: 400 })
        return Response.json(listFiles(after), {
          headers: { "Cache-Control": "no-store" },
        })
      },
    },
  },
})
