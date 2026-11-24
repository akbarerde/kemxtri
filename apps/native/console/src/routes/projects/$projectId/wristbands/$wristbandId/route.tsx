import { useSuspenseQuery } from "@tanstack/react-query"
import { Link, Outlet, createFileRoute, notFound } from "@tanstack/react-router"
import { IconTagOff } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@workspace/ui/components/empty"

import { datasetQuery } from "@/features/dataset/queries"
import { wristbandQuery } from "@/features/projects/queries"
import { STATUS_LABELS } from "@/features/projects/status"
import { WristbandSteps } from "@/features/projects/wristband-steps"
import type { WristbandDto } from "@/lib/ipc/bindings"
import { isNotFound } from "@/lib/ipc/errors"

export const Route = createFileRoute(
  "/projects/$projectId/wristbands/$wristbandId"
)({
  loader: async ({ context, params }) => {
    let wristband: WristbandDto
    try {
      wristband = await context.queryClient.ensureQueryData(
        wristbandQuery(params.wristbandId)
      )
    } catch (error) {
      if (isNotFound(error)) throw notFound()
      throw error
    }
    // A link that pairs a wristband with the wrong project is stale too.
    if (wristband.projectId !== params.projectId) throw notFound()
    await context.queryClient.ensureQueryData(datasetQuery(params.wristbandId))
  },
  notFoundComponent: WristbandNotFound,
  component: WristbandLayout,
})

function WristbandLayout() {
  const { projectId, wristbandId } = Route.useParams()
  const { data: wristband } = useSuspenseQuery(wristbandQuery(wristbandId))

  return (
    <div className="flex flex-1 flex-col gap-6 p-4 lg:p-6">
      <div className="flex flex-col gap-1">
        <h1 className="font-heading text-2xl font-semibold tracking-tight">
          {wristband.name}
        </h1>
        <p className="text-sm text-muted-foreground">
          {STATUS_LABELS[wristband.status]}
        </p>
      </div>
      <WristbandSteps projectId={projectId} wristbandId={wristbandId} />
      <Outlet />
    </div>
  )
}

function WristbandNotFound() {
  const { projectId } = Route.useParams()
  return (
    <div className="flex flex-1 p-4 lg:p-6">
      <Empty className="border">
        <EmptyHeader>
          <EmptyMedia variant="icon">
            <IconTagOff />
          </EmptyMedia>
          <EmptyTitle>Wristband not found</EmptyTitle>
          <EmptyDescription>It may have been deleted.</EmptyDescription>
        </EmptyHeader>
        <EmptyContent>
          <Button
            variant="outline"
            render={<Link to="/projects/$projectId" params={{ projectId }} />}
          >
            Back to project
          </Button>
        </EmptyContent>
      </Empty>
    </div>
  )
}
