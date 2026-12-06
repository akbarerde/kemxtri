import { lazy, Suspense } from "react"
import { createFileRoute, notFound } from "@tanstack/react-router"
import { PageSkeleton } from "@/components/page-skeleton"

const FixturePage = import.meta.env.DEV
  ? lazy(() => import("@/features/verification/fixture-page"))
  : null

export const Route = createFileRoute("/organizer-verification")({
  beforeLoad: () => {
    if (!import.meta.env.DEV) throw notFound()
  },
  component: VerificationRoute,
})

function VerificationRoute() {
  return (
    FixturePage && (
      <Suspense fallback={<PageSkeleton />}>
        <FixturePage />
      </Suspense>
    )
  )
}
