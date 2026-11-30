import { useState } from "react"
import { useQuery, useQueryClient } from "@tanstack/react-query"
import { toast } from "sonner"
import { Button } from "@workspace/ui/components/button"
import { Spinner } from "@workspace/ui/components/spinner"

import { PathValue } from "@/components/path-value"
import { useT } from "@/lib/i18n"
import { commands } from "@/lib/ipc/bindings"
import { SettingRow, SettingsSection } from "./settings-section"

const statusQuery = {
  queryKey: ["server-backups"],
  queryFn: () => commands.backupsStatus(),
  // The pull loop runs on its own: look again now and then.
  refetchInterval: 60_000,
} as const

/** Settings → Backups (Owners): the copy of the server's backups on this PC. */
export function BackupsSection() {
  const t = useT()
  const client = useQueryClient()
  const { data } = useQuery(statusQuery)
  const [pulling, setPulling] = useState(false)

  const pull = async () => {
    setPulling(true)
    try {
      const result = await commands.pullBackupsNow()
      client.setQueryData(statusQuery.queryKey, result)
      if (result.state === "ok") toast.success(t("backups.pulled"))
      else toast.error(t(`backups.state.${result.state}` as never))
    } catch {
      toast.error(t("backups.state.failed"))
    } finally {
      setPulling(false)
    }
  }

  const stateKey = `backups.state.${data?.state ?? "never"}` as const
  return (
    <SettingsSection
      id="backups"
      title={t("backups.title")}
      description={t("backups.description")}
    >
      <SettingRow
        label={t("backups.lastPull")}
        description={
          data?.detail && data.state !== "ok"
            ? `${t(stateKey as never)} (${data.detail})`
            : t(stateKey as never)
        }
      >
        <span className="text-sm">
          {data?.lastSuccessMs
            ? t.dateTime(data.lastSuccessMs)
            : t("backups.never")}
        </span>
        <Button size="sm" onClick={pull} disabled={pulling}>
          {pulling ? <Spinner /> : null}
          {pulling ? t("backups.pulling") : t("backups.pull")}
        </Button>
      </SettingRow>
      <SettingRow
        label={t("backups.newest")}
        description={
          data?.newestDate
            ? t("backups.newestText", {
                date: data.newestDate,
                size: ((data.newestSize ?? 0) / 1_048_576).toFixed(1),
                kept: data.kept,
                files: data.files,
              })
            : t("backups.none")
        }
      />
      {data?.folder ? (
        <SettingRow label={t("backups.folder")}>
          <PathValue label={t("backups.folder")} path={data.folder} />
        </SettingRow>
      ) : null}
    </SettingsSection>
  )
}
