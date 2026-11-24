import { useState } from "react"
import { useSuspenseQuery } from "@tanstack/react-query"
import { useNavigate } from "@tanstack/react-router"
import { IconCopy, IconDatabaseExport, IconRestore } from "@tabler/icons-react"
import { toast } from "sonner"
import {
  AlertDialog,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@workspace/ui/components/alert-dialog"
import { Button } from "@workspace/ui/components/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@workspace/ui/components/card"
import { Spinner } from "@workspace/ui/components/spinner"

import {
  backupInfoQuery,
  useBackupNow,
  useInspectBackup,
  useRestoreBackup,
} from "./queries"
import type { BackupSummary } from "./queries"
import { formatBytes, formatDateTime } from "@/lib/format"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { pickBackupFile, pickBackupSavePath } from "@/lib/ipc/files"

/** `KEMXTRI backup 2026-11-24 0905.zip`, in local time. */
function backupFileName(at: Date): string {
  const two = (n: number) => String(n).padStart(2, "0")
  const date = `${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())}`
  return `KEMXTRI backup ${date} ${two(at.getHours())}${two(at.getMinutes())}.zip`
}

/** A folder path in mono, with a copy button. */
function PathValue({ label, path }: { label: string; path: string }) {
  return (
    <div className="flex min-w-0 items-center gap-1">
      <span className="truncate font-mono text-xs" title={path}>
        {path}
      </span>
      <Button
        variant="ghost"
        size="icon-xs"
        aria-label={`Copy the ${label.toLowerCase()} path`}
        onClick={() => {
          navigator.clipboard
            .writeText(path)
            .then(() => toast.success("Path copied"))
            .catch(() => toast.error("Couldn't copy the path."))
        }}
      >
        <IconCopy />
      </Button>
    </div>
  )
}

/** Where the data lives, its backups, and backing up or restoring. */
export function DataCard() {
  const { data: info } = useSuspenseQuery(backupInfoQuery)
  const backupNow = useBackupNow()
  const inspect = useInspectBackup()
  const restore = useRestoreBackup()
  const navigate = useNavigate()
  const [pending, setPending] = useState<{
    path: string
    summary: BackupSummary
  } | null>(null)

  const startBackup = async () => {
    const path = await pickBackupSavePath(
      `${info.backupDir}\\${backupFileName(new Date())}`
    )
    if (!path) return
    backupNow.mutate(path, {
      onSuccess: (file) =>
        toast.success("Backup saved", { description: file.path }),
      onError: (error) => toast.error(commandErrorMessage(error)),
    })
  }

  const chooseBackup = async () => {
    const path = await pickBackupFile(info.backupDir)
    if (!path) return
    inspect.mutate(path, {
      onSuccess: (summary) => setPending({ path, summary }),
      onError: (error) => toast.error(commandErrorMessage(error)),
    })
  }

  const confirmRestore = () => {
    if (!pending) return
    restore.mutate(pending.path, {
      onSuccess: () => {
        setPending(null)
        toast.success("Backup restored")
        void navigate({ to: "/" })
      },
      onError: (error) => toast.error(commandErrorMessage(error)),
    })
  }

  const busy = backupNow.isPending || inspect.isPending || restore.isPending
  const latest = info.latest ?? null

  return (
    <Card>
      <CardHeader>
        <CardTitle>Data</CardTitle>
        <CardDescription>
          Projects, wristbands, data, canvases and artwork are kept on this PC.
          KEMXTRI Console backs them up each day it starts and keeps the newest
          14 daily backups.
        </CardDescription>
      </CardHeader>
      <CardContent>
        <dl className="grid gap-x-6 gap-y-3 text-sm sm:grid-cols-[max-content_minmax(0,1fr)] sm:items-center">
          <dt className="text-muted-foreground">Data folder</dt>
          <dd className="min-w-0">
            <PathValue label="Data folder" path={info.dataDir} />
          </dd>
          <dt className="text-muted-foreground">Backup folder</dt>
          <dd className="min-w-0">
            <PathValue label="Backup folder" path={info.backupDir} />
          </dd>
          <dt className="text-muted-foreground">Newest backup</dt>
          <dd className="min-w-0">
            {latest ? (
              <span title={latest.path}>
                {formatDateTime(latest.createdAtMs)} ·{" "}
                {formatBytes(latest.sizeBytes)}
              </span>
            ) : (
              <span className="text-muted-foreground">None yet</span>
            )}
          </dd>
        </dl>
      </CardContent>
      <CardFooter className="flex flex-wrap gap-2">
        <Button onClick={() => void startBackup()} disabled={busy}>
          {backupNow.isPending ? (
            <Spinner data-icon="inline-start" />
          ) : (
            <IconDatabaseExport data-icon="inline-start" />
          )}
          {backupNow.isPending ? "Backing up…" : "Back up now…"}
        </Button>
        <Button
          variant="outline"
          onClick={() => void chooseBackup()}
          disabled={busy}
        >
          {inspect.isPending ? (
            <Spinner data-icon="inline-start" />
          ) : (
            <IconRestore data-icon="inline-start" />
          )}
          Restore from backup…
        </Button>
      </CardFooter>

      <AlertDialog
        open={pending !== null}
        onOpenChange={(open) => {
          if (!open && !restore.isPending) setPending(null)
        }}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>
              Restore the backup from{" "}
              {formatDateTime(pending?.summary.createdAtMs ?? null)}?
            </AlertDialogTitle>
            <AlertDialogDescription>
              This replaces all projects, wristbands, data, canvases and artwork
              with the backup. The current data is backed up first.
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel disabled={restore.isPending}>
              Cancel
            </AlertDialogCancel>
            <Button
              variant="destructive"
              onClick={confirmRestore}
              disabled={restore.isPending}
            >
              {restore.isPending && <Spinner data-icon="inline-start" />}
              {restore.isPending ? "Restoring…" : "Restore"}
            </Button>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </Card>
  )
}
