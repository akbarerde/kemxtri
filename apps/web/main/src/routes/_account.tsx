import { createFileRoute, Outlet } from "@tanstack/react-router"
import { requireSession } from "@/server/session"

export const Route = createFileRoute("/_account")({
  beforeLoad: async ({ location }) => {
    const { user } = await requireSession({ data: location.href })
    return { user }
  },
  component: Outlet,
})
