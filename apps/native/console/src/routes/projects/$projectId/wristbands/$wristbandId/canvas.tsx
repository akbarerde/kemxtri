import { createFileRoute } from "@tanstack/react-router"

import { CanvasStep } from "@/features/canvas/canvas-step"
import { layoutQuery } from "@/features/canvas/queries"
import { artworkQuery } from "@/features/artwork/queries"

export const Route = createFileRoute(
  "/projects/$projectId/wristbands/$wristbandId/canvas"
)({
  loader: async ({ context, params }) => {
    await Promise.all([
      context.queryClient.ensureQueryData(artworkQuery(params.wristbandId)),
      context.queryClient.ensureQueryData(layoutQuery(params.wristbandId)),
    ])
  },
  component: CanvasPage,
})

function CanvasPage() {
  const { wristbandId } = Route.useParams()
  return <CanvasStep wristbandId={wristbandId} />
}
