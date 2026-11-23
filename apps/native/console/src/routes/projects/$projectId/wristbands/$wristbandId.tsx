import { useSuspenseQuery } from "@tanstack/react-query"
import {
  Link,
  createFileRoute,
  notFound,
  useNavigate,
  useRouter,
} from "@tanstack/react-router"
import { IconTagOff, IconTrash } from "@tabler/icons-react"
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
import { Button } from "@workspace/ui/components/button"
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@workspace/ui/components/empty"

import { formatQuantity } from "@/features/projects/quantity"
import {
  useDeleteWristband,
  useUpdateWristband,
  wristbandQuery,
} from "@/features/projects/queries"
import { STATUS_LABELS } from "@/features/projects/status"
import { WristbandForm } from "@/features/projects/wristband-form"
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
    return { crumb: wristband.name }
  },
  notFoundComponent: WristbandNotFound,
  component: WristbandPage,
})

function WristbandPage() {
  const { wristbandId } = Route.useParams()
  const { data: wristband } = useSuspenseQuery(wristbandQuery(wristbandId))
  const update = useUpdateWristband()
  const router = useRouter()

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
      <WristbandForm
        defaultValues={{
          name: wristband.name,
          category: wristband.category,
          quantity: formatQuantity(wristband.quantity),
          securityCut: wristband.securityCut,
          qrCode: wristband.qrCode,
          sequentialNumber: wristband.sequentialNumber,
        }}
        submitLabel="Save"
        pending={update.isPending}
        serverError={update.error}
        onSubmit={(input) =>
          update.mutate(
            { id: wristband.id, input },
            {
              onSuccess: () => {
                update.reset()
                toast.success("Saved")
                // Re-run loaders so the breadcrumb shows a new name.
                void router.invalidate()
              },
            }
          )
        }
        actions={<DeleteWristbandButton wristband={wristband} />}
      />
    </div>
  )
}

function DeleteWristbandButton({ wristband }: { wristband: WristbandDto }) {
  const remove = useDeleteWristband()
  const navigate = useNavigate()

  return (
    <AlertDialog>
      <AlertDialogTrigger
        render={<Button type="button" variant="destructive" />}
      >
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
            render={<Link to="/projects/$projectId" params={{ projectId }} />}
          >
            Back to project
          </Button>
        </EmptyContent>
      </Empty>
    </div>
  )
}
