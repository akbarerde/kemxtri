import { createFileRoute } from "@tanstack/react-router"

import { safeNext } from "@/lib/next-path"

// The root layout shows the sign-in page (outside the sidebar shell) and
// sends the user back to `next` once signed in.
export const Route = createFileRoute("/sign-in")({
  validateSearch: (search: Record<string, unknown>) => ({
    next: safeNext(search.next),
  }),
  component: () => null,
})
