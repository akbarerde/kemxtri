import { createFileRoute, redirect } from "@tanstack/react-router"

import { CanvasSkeleton } from "@/components/page-skeleton"
import { CanvasStep } from "@/features/canvas/canvas-step"
import { layoutQuery } from "@/features/canvas/queries"
import { artworkQuery } from "@/features/artwork/queries"
import { dataQuery } from "@/features/dataset/queries"

export const Route = createFileRoute(
  "/projects/$projectId/wristbands/$wristbandId/canvas"
)({
  loader: async ({ context, params }) => {
    const [artwork, data] = await Promise.all([
      context.queryClient.ensureQueryData(artworkQuery(params.wristbandId)),
      context.queryClient.ensureQueryData(dataQuery(params.wristbandId)),
    ])
    if (!artwork || data.source === null) {
      throw redirect({
        to: artwork
          ? "/projects/$projectId/wristbands/$wristbandId/data"
          : "/projects/$projectId/wristbands/$wristbandId/artwork",
        params,
        replace: true,
      })
    }
    await context.queryClient.ensureQueryData(layoutQuery(params.wristbandId))
  },
  component: CanvasPage,
  pendingComponent: CanvasSkeleton,
})

function CanvasPage() {
  const { wristbandId } = Route.useParams()
  return <CanvasStep wristbandId={wristbandId} />
}
