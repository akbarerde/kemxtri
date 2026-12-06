import { lazy, Suspense } from "react"
import { createFileRoute, notFound } from "@tanstack/react-router"
import { PageSkeleton } from "@/components/page-skeleton"

// Synthetic fixtures never ship: this route exists only under the dev server.
const FixturePage = import.meta.env.DEV
  ? lazy(() => import("@/features/verification/fixture-page"))
  : null

export const Route = createFileRoute("/organizer-verification-preview")({
  beforeLoad: () => {
    if (!import.meta.env.DEV) throw notFound()
  },
  component: () =>
    FixturePage && (
      <Suspense fallback={<PageSkeleton />}>
        <FixturePage />
      </Suspense>
    ),
})
