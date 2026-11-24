import { useSuspenseQuery } from "@tanstack/react-query"
import { createFileRoute, useNavigate } from "@tanstack/react-router"
import { IconTrash } from "@tabler/icons-react"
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

import { datasetQuery } from "@/features/dataset/queries"
import { LockBanner } from "@/features/dataset/lock-banner"
import { formatQuantity } from "@/features/projects/quantity"
import {
  useDeleteWristband,
  useUpdateWristband,
  wristbandQuery,
} from "@/features/projects/queries"
import { WristbandForm } from "@/features/projects/wristband-form"
import type { WristbandDto } from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"

export const Route = createFileRoute(
  "/projects/$projectId/wristbands/$wristbandId/"
)({
  component: WristbandSettings,
})

function WristbandSettings() {
  const { wristbandId } = Route.useParams()
  const { data: wristband } = useSuspenseQuery(wristbandQuery(wristbandId))
  const { data: dataset } = useSuspenseQuery(datasetQuery(wristbandId))
  const update = useUpdateWristband()
  const codesSetQuantity =
    wristband.qrCode &&
    (dataset.qrSource === "imported" || dataset.qrSource === "manual")

  return (
    <div className="flex flex-col gap-6">
      {dataset.locked && <LockBanner wristband={wristband} />}
      <WristbandForm
        key={`${dataset.locked}-${codesSetQuantity}`}
        locked={dataset.locked}
        quantityFollowsCodes={codesSetQuantity}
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
