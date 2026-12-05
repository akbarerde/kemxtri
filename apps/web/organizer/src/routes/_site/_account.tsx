import { createFileRoute, Outlet } from "@tanstack/react-router"
import { useEffect } from "react"
import { noteUserActivity, watchUserActivity } from "@workspace/auth-client"
import { requireSession } from "@/lib/organizer"

export const Route = createFileRoute("/_site/_account")({
  beforeLoad: async ({ location }) => {
    const { user } = await requireSession({ data: location.href })
    return { user }
  },
  component: AccountLayout,
})

function AccountLayout() {
  useEffect(
    () =>
      watchUserActivity(() => {
        void noteUserActivity()
          .then((response) => {
            if (response.status === 401) window.location.assign("/sign-in")
          })
          .catch(() => undefined)
      }),
    []
  )
  return <Outlet />
}
