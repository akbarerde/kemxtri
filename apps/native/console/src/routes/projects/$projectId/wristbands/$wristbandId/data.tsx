import { createFileRoute } from "@tanstack/react-router"

import { DataStep } from "@/features/dataset/data-step"
import { datasetQuery } from "@/features/dataset/queries"
import { projectQuery } from "@/features/projects/queries"

export const Route = createFileRoute(
  "/projects/$projectId/wristbands/$wristbandId/data"
)({
  loader: async ({ context, params }) => {
    await Promise.all([
      context.queryClient.ensureQueryData(datasetQuery(params.wristbandId)),
      context.queryClient.ensureQueryData(projectQuery(params.projectId)),
    ])
  },
  component: DataPage,
})

function DataPage() {
  const { wristbandId } = Route.useParams()
  return <DataStep wristbandId={wristbandId} />
}
