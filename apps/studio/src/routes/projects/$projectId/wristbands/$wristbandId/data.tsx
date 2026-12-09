import { createFileRoute, redirect } from "@tanstack/react-router"

import { TableSkeleton } from "@/components/page-skeleton"
import { artworkQuery } from "@/features/artwork/queries"
import { DataStep } from "@/features/dataset/data-step"
import { dataQuery } from "@/features/dataset/queries"
import { projectQuery } from "@/features/projects/queries"

export const Route = createFileRoute(
  "/projects/$projectId/wristbands/$wristbandId/data"
)({
  loader: async ({ context, params }) => {
    const artwork = await context.queryClient.ensureQueryData(
      artworkQuery(params.wristbandId)
    )
    if (!artwork) {
      throw redirect({
        to: "/projects/$projectId/wristbands/$wristbandId/artwork",
        params,
        replace: true,
      })
    }
    await Promise.all([
      context.queryClient.ensureQueryData(dataQuery(params.wristbandId)),
      context.queryClient.ensureQueryData(projectQuery(params.projectId)),
    ])
  },
  component: DataPage,
  pendingComponent: TableSkeleton,
})

function DataPage() {
  const { wristbandId } = Route.useParams()
  return <DataStep wristbandId={wristbandId} />
}
