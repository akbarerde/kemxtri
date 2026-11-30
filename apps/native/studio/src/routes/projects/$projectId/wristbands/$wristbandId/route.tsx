import { useState } from "react"
import { useQuery, useSuspenseQuery } from "@tanstack/react-query"
import {
  Link,
  Outlet,
  createFileRoute,
  notFound,
  useNavigate,
} from "@tanstack/react-router"
import {
  IconArrowLeft,
  IconAlertTriangle,
  IconCircleCheck,
  IconCircleCheckFilled,
  IconDotsVertical,
  IconLayersIntersect,
  IconLoader,
  IconPencil,
  IconStack2,
  IconTag,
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
} from "@workspace/ui/components/alert-dialog"
import { Badge } from "@workspace/ui/components/badge"
import { Button } from "@workspace/ui/components/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@workspace/ui/components/dropdown-menu"
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@workspace/ui/components/empty"

import { codeClashesQuery, dataQuery } from "@/features/dataset/queries"
import {
  projectQuery,
  useDeleteWristband,
  wristbandQuery,
} from "@/features/projects/queries"
import { STATUS_LABEL_KEYS } from "@/features/projects/status"
import { WristbandDialog } from "@/features/projects/wristband-dialog"
import { WristbandNext } from "@/features/projects/wristband-next"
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

const STATUS_ICONS = {
  in_progress: IconLoader,
  ready_to_export: IconCircleCheck,
  exported: IconCircleCheckFilled,
}

function WristbandLayout() {
  const { projectId, wristbandId } = Route.useParams()
  const { data: project } = useSuspenseQuery(projectQuery(projectId))
  const { data: wristband } = useSuspenseQuery(wristbandQuery(wristbandId))
  const { data: clashes } = useQuery(codeClashesQuery(wristbandId))
  const hasClash = (clashes?.length ?? 0) > 0
  const [editing, setEditing] = useState(false)
  const t = useT()
  const StatusIcon = hasClash
    ? IconAlertTriangle
    : STATUS_ICONS[wristband.status]
  const details = [
    { key: "category", Icon: IconTag, value: wristband.category },
    { key: "material", Icon: IconLayersIntersect, value: wristband.material },
    {
      key: "quantity",
      Icon: IconStack2,
      value: t("wristband.pcs", { count: wristband.quantity }),
    },
  ].filter(({ value }) => value !== "")

  return (
    <div className="flex min-w-0 flex-1 flex-col gap-5 p-4 lg:p-6">
      <header className="flex flex-wrap items-start gap-x-6 gap-y-3 border-b pb-4">
        <div className="flex min-w-0 flex-1 basis-60 flex-col gap-1">
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5">
            <h1 className="font-heading text-2xl font-semibold tracking-tight wrap-anywhere">
              {wristband.name}
            </h1>
            <Badge variant={hasClash ? "destructive" : "secondary"}>
              <StatusIcon aria-hidden data-icon="inline-start" />
              {t(
                hasClash
                  ? "wristband.codeClash"
                  : STATUS_LABEL_KEYS[wristband.status]
              )}
            </Badge>
          </div>
          <ul className="flex flex-wrap items-center gap-x-4 gap-y-1 text-sm text-muted-foreground tabular-nums">
            {details.map(({ key, Icon, value }) => (
              <li key={key} className="flex min-w-0 items-center gap-1.5">
                <Icon aria-hidden className="size-4 shrink-0" />
                <span className="wrap-anywhere">{value}</span>
              </li>
            ))}
          </ul>
          {wristband.description && (
            <p className="max-w-xl text-sm wrap-anywhere whitespace-pre-line text-muted-foreground">
              {wristband.description}
            </p>
          )}
        </div>
        <div className="ml-auto flex shrink-0 items-center gap-2">
          <Button
            variant="outline"
            nativeButton={false}
            className="max-w-64"
            render={<Link to="/projects/$projectId" params={{ projectId }} />}
          >
            <IconArrowLeft data-icon="inline-start" />
            <span className="truncate">
              {t("wristband.backToNamedProject", { name: project.name })}
            </span>
          </Button>
          <WristbandActions
            wristband={wristband}
            onEdit={() => setEditing(true)}
          />
        </div>
      </header>
      <Outlet />
      <WristbandNext projectId={projectId} wristbandId={wristbandId} />
      <WristbandDialog
        projectId={projectId}
        wristband={wristband}
        open={editing}
        onOpenChange={setEditing}
      />
    </div>
  )
}

function WristbandActions({
  wristband,
  onEdit,
}: {
  wristband: WristbandDto
  onEdit: () => void
}) {
  const [deleting, setDeleting] = useState(false)
  const remove = useDeleteWristband()
  const navigate = useNavigate()
  const t = useT()

  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger
          render={<Button variant="outline" size="icon" />}
          aria-label={t("common.actionsFor", { name: wristband.name })}
        >
          <IconDotsVertical aria-hidden />
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">
          <DropdownMenuGroup>
            <DropdownMenuItem onClick={onEdit}>
              <IconPencil aria-hidden />
              {t("common.editEllipsis")}
            </DropdownMenuItem>
            <DropdownMenuItem
              variant="destructive"
              onClick={() => setDeleting(true)}
            >
              <IconTrash aria-hidden />
              {t("common.delete")}
            </DropdownMenuItem>
          </DropdownMenuGroup>
        </DropdownMenuContent>
      </DropdownMenu>
      <AlertDialog open={deleting} onOpenChange={setDeleting}>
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
                      translate("wristband.deletedOne", {
                        name: wristband.name,
                      })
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
    </>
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
