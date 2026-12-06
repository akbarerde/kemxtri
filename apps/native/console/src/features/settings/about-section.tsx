import { useQuery } from "@tanstack/react-query"
import { Skeleton } from "@kemxtri/ui/components/skeleton"

import { SettingRow, SettingsSection } from "./settings-section"
import { PathValue } from "@/components/path-value"
import { useSession } from "@kemxtri/auth-client/session"

import { appInfoQuery } from "@/lib/ipc/queries"
import { useT } from "@/lib/i18n"

/** The app version, the server it talks to and the log file. */
export function AboutSection() {
  const { data, isPending, isError } = useQuery(appInfoQuery)
  const t = useT()
  const { serverUrl } = useSession()
  const pending = <Skeleton className="h-4 w-32" />
  const unavailable = (
    <span className="text-sm text-muted-foreground">
      {t("settings.unavailable")}
    </span>
  )

  return (
    <SettingsSection id="about" title={t("settings.about.title")}>
      <SettingRow label={t("settings.version")} description="KEMXTRI Console">
        {isPending ? (
          pending
        ) : isError ? (
          unavailable
        ) : (
          <span className="font-mono text-sm">v{data.version}</span>
        )}
      </SettingRow>
      <SettingRow
        label={t("settings.server")}
        description={t("settings.serverText")}
      >
        <span className="font-mono text-xs text-muted-foreground">
          {serverUrl}
        </span>
      </SettingRow>
      <SettingRow
        label={t("settings.logFile")}
        description={t("settings.logFileText")}
      >
        {isPending ? (
          pending
        ) : isError ? (
          unavailable
        ) : (
          <PathValue
            label={t("settings.logFile")}
            path={`${data.dataDir}\\logs\\kemxtri.log`}
          />
        )}
      </SettingRow>
    </SettingsSection>
  )
}
