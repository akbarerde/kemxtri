import { createFileRoute } from "@tanstack/react-router"

import { ArtworkSkeleton } from "@/components/page-skeleton"
import { ArtworkStep } from "@/features/artwork/artwork-step"
import { artworkQuery } from "@/features/artwork/queries"

export const Route = createFileRoute(
  "/projects/$projectId/wristbands/$wristbandId/artwork"
)({
  loader: async ({ context, params }) => {
    await context.queryClient.ensureQueryData(artworkQuery(params.wristbandId))
  },
  component: ArtworkPage,
  pendingComponent: ArtworkSkeleton,
})

function ArtworkPage() {
  const { wristbandId } = Route.useParams()
  return <ArtworkStep wristbandId={wristbandId} />
}
