import { createFileRoute } from "@tanstack/react-router"

import { ArtworkStep } from "@/features/artwork/artwork-step"
import { artworkQuery } from "@/features/artwork/queries"

export const Route = createFileRoute(
  "/projects/$projectId/wristbands/$wristbandId/artwork"
)({
  loader: async ({ context, params }) => {
    await context.queryClient.ensureQueryData(artworkQuery(params.wristbandId))
    return { crumb: "Artwork" }
  },
  component: ArtworkPage,
})

function ArtworkPage() {
  const { wristbandId } = Route.useParams()
  return <ArtworkStep wristbandId={wristbandId} />
}
