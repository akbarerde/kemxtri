import { useQuery } from "@tanstack/react-query"
import { Skeleton } from "@workspace/ui/components/skeleton"

import { SettingRow, SettingsSection } from "./settings-section"
import { PathValue } from "@/components/path-value"
import { appInfoQuery } from "@/lib/ipc/queries"

/** The app version, its database schema and the log file. */
export function AboutSection() {
  const { data, isPending, isError } = useQuery(appInfoQuery)
  const pending = <Skeleton className="h-4 w-32" />
  const unavailable = (
    <span className="text-sm text-muted-foreground">Unavailable</span>
  )

  return (
    <SettingsSection id="about" title="About">
      <SettingRow label="Version" description="KEMXTRI Console">
        {isPending ? (
          pending
        ) : isError ? (
          unavailable
        ) : (
          <span className="font-mono text-sm">v{data.version}</span>
        )}
      </SettingRow>
      <SettingRow
        label="Database"
        description="The data format of each part of the app."
      >
        {isPending ? (
          pending
        ) : isError ? (
          unavailable
        ) : (
          <span className="flex flex-wrap justify-end gap-x-3 gap-y-1 font-mono text-xs text-muted-foreground">
            {data.schema.map((part) => (
              <span key={part.module}>
                {part.module} v{part.version}
              </span>
            ))}
          </span>
        )}
      </SettingRow>
      <SettingRow
        label="Log file"
        description="Problems are written here; send it along when asking for help."
      >
        {isPending ? (
          pending
        ) : isError ? (
          unavailable
        ) : (
          <PathValue
            label="Log file"
            path={`${data.dataDir}\\logs\\kemxtri.log`}
          />
        )}
      </SettingRow>
    </SettingsSection>
  )
}
