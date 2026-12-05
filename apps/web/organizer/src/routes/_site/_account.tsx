import { createFileRoute, Outlet } from "@tanstack/react-router"
import { requireSession } from "@/lib/organizer"

export const Route = createFileRoute("/_site/_account")({
  beforeLoad: async ({ location }) => {
    const { user } = await requireSession({ data: location.href })
    return { user }
  },
  component: Outlet,
})
