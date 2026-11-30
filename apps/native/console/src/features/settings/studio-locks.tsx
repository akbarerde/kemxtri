import { useState } from "react"
import { useQuery, useQueryClient } from "@tanstack/react-query"
import { toast } from "sonner"
import { api, useServerMutation } from "@workspace/api-client"
import type { StudioSharedProjectDto } from "@workspace/api-client"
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
import { Spinner } from "@workspace/ui/components/spinner"

import { toastError } from "@/lib/conflict"
import { useT } from "@/lib/i18n"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { SettingsSection } from "./settings-section"

const projectsQuery = {
  queryKey: ["studio", "locks"],
  queryFn: () => api.studioListProjects(),
  networkMode: "always",
} as const

/** Settings → Studio locks (Owners): who holds which Studio project, with Break lock. */
export function StudioLocksSection() {
  const t = useT()
  const { data, error } = useQuery(projectsQuery)
  const [breaking, setBreaking] = useState<StudioSharedProjectDto | null>(null)
  const locked = (data ?? []).filter((project) => project.lock)

  return (
    <SettingsSection
      id="studio-locks"
      title={t("studioLocks.title")}
      description={t("studioLocks.description")}
    >
      {data ? (
        locked.length > 0 ? (
          locked.map((project) => (
            <LockRow
              key={project.id}
              project={project}
              onBreak={() => setBreaking(project)}
            />
          ))
        ) : (
          <p className="p-5 text-sm text-muted-foreground">
            {t("studioLocks.none")}
          </p>
        )
      ) : (
        <div className="p-5 text-sm">
          {error ? (
            <p role="alert" className="text-destructive">
              {commandErrorMessage(error)}
            </p>
          ) : (
            <Spinner />
          )}
        </div>
      )}
      <BreakDialog project={breaking} onClose={() => setBreaking(null)} />
    </SettingsSection>
  )
}

function holderOf(
  project: StudioSharedProjectDto,
  t: ReturnType<typeof useT>
): { name: string; device: string } {
  const lock = project.lock
  return {
    name: lock?.name ?? "",
    device:
      lock?.deviceName ||
      lock?.deviceId.slice(0, 8) ||
      t("studioLocks.unknownDevice"),
  }
}

function LockRow({
  project,
  onBreak,
}: {
  project: StudioSharedProjectDto
  onBreak: () => void
}) {
  const t = useT()
  const holder = holderOf(project, t)
  return (
    <div
      data-testid="studio-lock-row"
      className="flex flex-col gap-3 px-5 py-4 sm:flex-row sm:items-center sm:justify-between sm:gap-8"
    >
      <div className="flex min-w-0 flex-col gap-0.5">
        <span className="flex items-center gap-2 text-sm font-medium">
          {project.name}
          {project.latestVersion != null && (
            <Badge variant="outline">
              {t("studioLocks.version", { version: project.latestVersion })}
            </Badge>
          )}
        </span>
        <span className="truncate text-sm text-muted-foreground">
          {t("studioLocks.heldBy", {
            ...holder,
            since: t.dateTime(project.lock?.sinceMs ?? null),
          })}
        </span>
      </div>
      <Button variant="outline" size="sm" onClick={onBreak}>
        {t("studioLocks.break")}
      </Button>
    </div>
  )
}

function BreakDialog({
  project,
  onClose,
}: {
  project: StudioSharedProjectDto | null
  onClose: () => void
}) {
  const t = useT()
  const client = useQueryClient()
  const breakLock = useServerMutation(
    (projectId: string) => api.studioBreakLock(projectId),
    {
      onSuccess: () => client.invalidateQueries({ queryKey: ["studio"] }),
    }
  )
  const holder = project ? holderOf(project, t) : null

  return (
    <AlertDialog
      open={project !== null}
      onOpenChange={(open) => {
        if (!open && !breakLock.isPending) onClose()
      }}
    >
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>
            {t("studioLocks.breakTitle", { name: project?.name ?? "" })}
          </AlertDialogTitle>
          <AlertDialogDescription>
            {t("studioLocks.breakQuestion", {
              holder: holder ? `${holder.name} (${holder.device})` : "",
            })}
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel disabled={breakLock.isPending}>
            {t("common.cancel")}
          </AlertDialogCancel>
          <AlertDialogAction
            data-testid="confirm-break-lock"
            disabled={breakLock.isPending}
            onClick={(event) => {
              event.preventDefault()
              if (!project) return
              breakLock.mutate(project.id, {
                onSuccess: () => {
                  toast.success(t("studioLocks.broken"))
                  onClose()
                },
                onError: toastError,
              })
            }}
          >
            {breakLock.isPending && <Spinner data-icon="inline-start" />}
            {t("studioLocks.break")}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}
