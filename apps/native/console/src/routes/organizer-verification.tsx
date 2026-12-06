import { lazy, Suspense } from "react"
import { createFileRoute } from "@tanstack/react-router"
import { PageSkeleton } from "@/components/page-skeleton"

const VerificationPage = lazy(() => import("@/features/verification/page"))

export const Route = createFileRoute("/organizer-verification")({
  component: () => (
    <Suspense fallback={<PageSkeleton />}>
      <VerificationPage />
    </Suspense>
  ),
})
