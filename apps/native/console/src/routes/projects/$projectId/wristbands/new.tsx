import { Link, createFileRoute, useNavigate } from "@tanstack/react-router"
import { toast } from "sonner"
import { Button } from "@workspace/ui/components/button"

import { useAddWristband } from "@/features/projects/queries"
import { WRISTBAND_DEFAULTS } from "@/features/projects/schemas"
import { WristbandForm } from "@/features/projects/wristband-form"

export const Route = createFileRoute("/projects/$projectId/wristbands/new")({
  loader: () => ({ crumb: "New wristband" }),
  component: NewWristbandPage,
})

function NewWristbandPage() {
  const { projectId } = Route.useParams()
  const add = useAddWristband()
  const navigate = useNavigate()

  return (
    <div className="flex flex-1 flex-col gap-6 p-4 lg:p-6">
      <div className="flex flex-col gap-1">
        <h1 className="font-heading text-2xl font-semibold tracking-tight">
          New wristband
        </h1>
        <p className="text-sm text-muted-foreground">
          Artwork, codes and export follow once the wristband exists.
        </p>
      </div>
      <WristbandForm
        defaultValues={WRISTBAND_DEFAULTS}
        submitLabel="Add wristband"
        pending={add.isPending}
        serverError={add.error}
        onSubmit={(input) =>
          add.mutate(
            { projectId, input },
            {
              onSuccess: (wristband) => {
                toast.success(`Wristband “${wristband.name}” added`)
                void navigate({
                  to: "/projects/$projectId",
                  params: { projectId },
                })
              },
            }
          )
        }
        actions={
          <Button
            variant="outline"
            render={<Link to="/projects/$projectId" params={{ projectId }} />}
          >
            Cancel
          </Button>
        }
      />
    </div>
  )
}
