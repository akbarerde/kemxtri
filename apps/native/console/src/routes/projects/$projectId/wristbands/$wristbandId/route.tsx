import { useState } from "react"
import { useSuspenseQuery } from "@tanstack/react-query"
import {
  Link,
  Outlet,
  createFileRoute,
  notFound,
  useNavigate,
} from "@tanstack/react-router"
import { IconPencil, IconTagOff, IconTrash } from "@tabler/icons-react"
import { toast } from "sonner"
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@workspace/ui/components/alert-dialog"
import { Badge } from "@workspace/ui/components/badge"
import { Button } from "@workspace/ui/components/button"
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@workspace/ui/components/empty"

import { dataQuery } from "@/features/dataset/queries"
import { formatQuantity } from "@/features/projects/quantity"
import { useDeleteWristband, wristbandQuery } from "@/features/projects/queries"
import { STATUS_LABELS } from "@/features/projects/status"
import { WristbandDialog } from "@/features/projects/wristband-dialog"
import { WristbandTabs } from "@/features/projects/wristband-tabs"
import type { WristbandDto } from "@/lib/ipc/bindings"
import { commandErrorMessage, isNotFound } from "@/lib/ipc/errors"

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
    await context.queryClient.ensureQueryData(dataQuery(params.wristbandId))
  },
  notFoundComponent: WristbandNotFound,
  component: WristbandLayout,
})

function WristbandLayout() {
  const { projectId, wristbandId } = Route.useParams()
  const { data: wristband } = useSuspenseQuery(wristbandQuery(wristbandId))
  const [editing, setEditing] = useState(false)
  const details = [
    wristband.category,
    wristband.material,
    `${formatQuantity(wristband.quantity)} pcs`,
  ].filter((part) => part !== "")

  return (
    <div className="flex flex-1 flex-col gap-6 p-4 lg:p-6">
      <header className="flex flex-wrap items-start justify-between gap-4">
        <div className="flex max-w-2xl flex-col gap-1">
          <div className="flex items-center gap-2">
            <h1 className="font-heading text-2xl font-semibold tracking-tight">
              {wristband.name}
            </h1>
            <Badge variant="outline" className="text-muted-foreground">
              {STATUS_LABELS[wristband.status]}
            </Badge>
          </div>
          <p className="text-sm text-muted-foreground tabular-nums">
            {details.join(" · ")}
          </p>
          {wristband.description && (
            <p className="text-sm whitespace-pre-line text-muted-foreground">
              {wristband.description}
            </p>
          )}
        </div>
        <div className="flex gap-2">
          <Button variant="outline" onClick={() => setEditing(true)}>
            <IconPencil data-icon="inline-start" />
            Edit
          </Button>
          <DeleteWristbandButton wristband={wristband} />
        </div>
      </header>
      <WristbandTabs projectId={projectId} wristbandId={wristbandId} />
      <Outlet />
      <WristbandDialog
        projectId={projectId}
        wristband={wristband}
        open={editing}
        onOpenChange={setEditing}
      />
    </div>
  )
}

function DeleteWristbandButton({ wristband }: { wristband: WristbandDto }) {
  const remove = useDeleteWristband()
  const navigate = useNavigate()

  return (
    <AlertDialog>
      <AlertDialogTrigger render={<Button variant="destructive" />}>
        <IconTrash data-icon="inline-start" />
        Delete
      </AlertDialogTrigger>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>Delete wristband</AlertDialogTitle>
          <AlertDialogDescription>
            Delete “{wristband.name}”? This cannot be undone.
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>Cancel</AlertDialogCancel>
          <AlertDialogAction
            variant="destructive"
            disabled={remove.isPending}
            onClick={() =>
              remove.mutate(wristband.id, {
                onSuccess: () => {
                  toast.success(`Wristband “${wristband.name}” deleted`)
                  void navigate({
                    to: "/projects/$projectId",
                    params: { projectId: wristband.projectId },
                  })
                },
                onError: (error) => toast.error(commandErrorMessage(error)),
              })
            }
          >
            Delete
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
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
            nativeButton={false}
            render={<Link to="/projects/$projectId" params={{ projectId }} />}
          >
            Back to project
          </Button>
        </EmptyContent>
      </Empty>
    </div>
  )
}
