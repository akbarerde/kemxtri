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
import { commandErrorMessage } from "@/lib/ipc/errors"
import { pickBackupFile, pickBackupSavePath } from "@/lib/ipc/files"
import { useT } from "@/lib/i18n"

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
  const t = useT()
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
        toast.success(t("settings.backupSaved"), { description: file.path }),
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
        toast.success(t("settings.restored"))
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
      title={t("settings.data.title")}
      description={t("settings.data.description")}
    >
      <SettingRow
        label={t("settings.dataFolder")}
        description={t("settings.dataFolderText")}
      >
        <PathValue label={t("settings.dataFolder")} path={info.dataDir} />
      </SettingRow>
      <SettingRow
        label={t("settings.backupFolder")}
        description={t("settings.backupFolderText")}
      >
        <PathValue label={t("settings.backupFolder")} path={info.backupDir} />
      </SettingRow>
      <SettingRow
        label={t("settings.automatic")}
        description={t("settings.automaticText")}
      >
        <Badge variant="outline" className="px-1.5 text-muted-foreground">
          {t("settings.automaticCount", { count: info.automaticCount })}
        </Badge>
      </SettingRow>
      <SettingRow
        label={t("settings.newest")}
        description={
          latest ? (
            <span title={latest.path}>
              {t.dateTime(latest.createdAtMs)} · {t.bytes(latest.sizeBytes)}
            </span>
          ) : (
            t("settings.noneYet")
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
          {backupNow.isPending
            ? t("settings.backingUp")
            : t("settings.backUpNow")}
        </Button>
      </SettingRow>
      <SettingRow
        label={t("settings.restore")}
        description={t("settings.restoreText")}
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
          {t("settings.restoreFrom")}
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
              {t("settings.restoreTitle", {
                date: t.dateTime(pending?.summary.createdAtMs ?? null),
              })}
            </AlertDialogTitle>
            <AlertDialogDescription>
              {t("settings.restoreDescription")}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel disabled={restore.isPending}>
              {t("common.cancel")}
            </AlertDialogCancel>
            <Button
              variant="destructive"
              onClick={confirmRestore}
              disabled={restore.isPending}
            >
              {restore.isPending && <Spinner data-icon="inline-start" />}
              {restore.isPending
                ? t("settings.restoring")
                : t("settings.restore")}
            </Button>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </SettingsSection>
  )
}
