import { useState } from "react"
import { useSuspenseQuery } from "@tanstack/react-query"
import {
  Link,
  Outlet,
  createFileRoute,
  notFound,
  useNavigate,
} from "@tanstack/react-router"
import {
  IconPencil,
  IconPrinter,
  IconTagOff,
  IconTrash,
} from "@tabler/icons-react"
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
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@workspace/ui/components/tooltip"
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@workspace/ui/components/empty"

import { dataQuery } from "@/features/dataset/queries"
import { canGenerate } from "@/features/generate/batch-generate-dialog"
import { GenerateDialog } from "@/features/generate/generate-dialog"
import { useDeleteWristband, wristbandQuery } from "@/features/projects/queries"
import { STATUS_LABEL_KEYS } from "@/features/projects/status"
import { WristbandDialog } from "@/features/projects/wristband-dialog"
import { WristbandTabs } from "@/features/projects/wristband-tabs"
import type { WristbandDto } from "@/lib/ipc/bindings"
import { commandErrorMessage, isNotFound } from "@/lib/ipc/errors"
import { translate, useT } from "@/lib/i18n"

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
  const [generating, setGenerating] = useState(false)
  const t = useT()
  const ready = canGenerate(wristband)
  const details = [
    wristband.category,
    wristband.material,
    t("wristband.pcs", { count: wristband.quantity }),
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
              {t(STATUS_LABEL_KEYS[wristband.status])}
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
          <Tooltip>
            <TooltipTrigger render={<span tabIndex={ready ? -1 : 0} />}>
              <Button disabled={!ready} onClick={() => setGenerating(true)}>
                <IconPrinter data-icon="inline-start" />
                {t("canvas.generateEllipsis")}
              </Button>
            </TooltipTrigger>
            {!ready && (
              <TooltipContent>{t("generate.notReady")}</TooltipContent>
            )}
          </Tooltip>
          <Button variant="outline" onClick={() => setEditing(true)}>
            <IconPencil data-icon="inline-start" />
            {t("common.edit")}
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
      <GenerateDialog
        wristbandId={wristbandId}
        open={generating}
        onOpenChange={setGenerating}
      />
    </div>
  )
}

function DeleteWristbandButton({ wristband }: { wristband: WristbandDto }) {
  const remove = useDeleteWristband()
  const navigate = useNavigate()
  const t = useT()

  return (
    <AlertDialog>
      <AlertDialogTrigger render={<Button variant="destructive" />}>
        <IconTrash data-icon="inline-start" />
        {t("common.delete")}
      </AlertDialogTrigger>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>{t("wristband.deleteOne")}</AlertDialogTitle>
          <AlertDialogDescription>
            {t("common.deleteNamed", { name: wristband.name })}
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>{t("common.cancel")}</AlertDialogCancel>
          <AlertDialogAction
            variant="destructive"
            disabled={remove.isPending}
            onClick={() =>
              remove.mutate(wristband.id, {
                onSuccess: () => {
                  toast.success(
                    translate("wristband.deletedOne", { name: wristband.name })
                  )
                  void navigate({
                    to: "/projects/$projectId",
                    params: { projectId: wristband.projectId },
                  })
                },
                onError: (error) => toast.error(commandErrorMessage(error)),
              })
            }
          >
            {t("common.delete")}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}

function WristbandNotFound() {
  const { projectId } = Route.useParams()
  const t = useT()
  return (
    <div className="flex flex-1 p-4 lg:p-6">
      <Empty className="border">
        <EmptyHeader>
          <EmptyMedia variant="icon">
            <IconTagOff />
          </EmptyMedia>
          <EmptyTitle>{t("wristband.notFound")}</EmptyTitle>
          <EmptyDescription>
            {t("wristband.notFoundDescription")}
          </EmptyDescription>
        </EmptyHeader>
        <EmptyContent>
          <Button
            variant="outline"
            nativeButton={false}
            render={<Link to="/projects/$projectId" params={{ projectId }} />}
          >
            {t("wristband.backToProject")}
          </Button>
        </EmptyContent>
      </Empty>
    </div>
  )
}
