import { useState } from "react"
import { useSuspenseQuery } from "@tanstack/react-query"
import { useNavigate } from "@tanstack/react-router"
import { IconDatabaseExport, IconRestore } from "@tabler/icons-react"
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
import { Badge } from "@workspace/ui/components/badge"
import { Button } from "@workspace/ui/components/button"
import { Spinner } from "@workspace/ui/components/spinner"

import {
  backupInfoQuery,
  useBackupNow,
  useInspectBackup,
  useRestoreBackup,
} from "./queries"
import type { BackupSummary } from "./queries"
import { SettingRow, SettingsSection } from "./settings-section"
import { PathValue } from "@/components/path-value"
import { formatBytes, formatDateTime } from "@/lib/format"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { pickBackupFile, pickBackupSavePath } from "@/lib/ipc/files"

/** `KEMXTRI backup 2026-11-24 0905.zip`, in local time. */
function backupFileName(at: Date): string {
  const two = (n: number) => String(n).padStart(2, "0")
  const date = `${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())}`
  return `KEMXTRI backup ${date} ${two(at.getHours())}${two(at.getMinutes())}.zip`
}

/** Where the data lives, its backups, and backing up or restoring. */
export function DataSection() {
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
    <SettingsSection
      id="data"
      title="Data & backups"
      description="Projects, wristbands, data, canvases and artwork are kept on this PC."
    >
      <SettingRow
        label="Data folder"
        description="The database and the artwork files."
      >
        <PathValue label="Data folder" path={info.dataDir} />
      </SettingRow>
      <SettingRow
        label="Backup folder"
        description="Where backups are saved by default."
      >
        <PathValue label="Backup folder" path={info.backupDir} />
      </SettingRow>
      <SettingRow
        label="Automatic backups"
        description="Made once a day when the app starts; the newest 14 are kept."
      >
        <Badge variant="outline" className="px-1.5 text-muted-foreground">
          {info.automaticCount} of 14
        </Badge>
      </SettingRow>
      <SettingRow
        label="Newest backup"
        description={
          latest ? (
            <span title={latest.path}>
              {formatDateTime(latest.createdAtMs)} ·{" "}
              {formatBytes(latest.sizeBytes)}
            </span>
          ) : (
            "None yet"
          )
        }
      >
        <Button
          variant="outline"
          size="sm"
          onClick={() => void startBackup()}
          disabled={busy}
        >
          {backupNow.isPending ? (
            <Spinner data-icon="inline-start" />
          ) : (
            <IconDatabaseExport data-icon="inline-start" />
          )}
          {backupNow.isPending ? "Backing up…" : "Back up now…"}
        </Button>
      </SettingRow>
      <SettingRow
        label="Restore"
        description="Replace all data with a backup. The current data is backed up first."
      >
        <Button
          variant="outline"
          size="sm"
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
      </SettingRow>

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
    </SettingsSection>
  )
}
