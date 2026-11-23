import { useQuery } from "@tanstack/react-query"
import { Skeleton } from "@workspace/ui/components/skeleton"
import { SidebarMenu, SidebarMenuItem } from "@workspace/ui/components/sidebar"

import { useT } from "@/lib/i18n"
import { appInfoQuery } from "@/lib/ipc/queries"

/** Sidebar footer showing the app version and where its data lives. */
export function AppInfoFooter() {
  const { data, isPending, isError } = useQuery(appInfoQuery)
  const t = useT()

  return (
    // Hidden while the sidebar is collapsed to icons.
    <SidebarMenu className="group-data-[collapsible=icon]:hidden">
      <SidebarMenuItem className="flex flex-col gap-1 px-2 py-1.5 text-xs">
        {isPending ? (
          <>
            <Skeleton className="h-4 w-24" />
            <Skeleton className="h-3 w-40" />
          </>
        ) : isError ? (
          <span className="text-muted-foreground">
            {t("app.infoUnavailable")}
          </span>
        ) : (
          <>
            <span className="font-medium text-sidebar-foreground">
              KEMXTRI Console v{data.version}
            </span>
            <span
              className="truncate font-mono text-muted-foreground"
              title={data.dataDir}
            >
              {data.dataDir}
            </span>
          </>
        )}
      </SidebarMenuItem>
    </SidebarMenu>
  )
}
