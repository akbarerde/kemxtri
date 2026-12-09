import { useQuery } from "@tanstack/react-query"
import { Link } from "@tanstack/react-router"
import { IconHelp, IconSelector, IconSettings } from "@tabler/icons-react"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@kemxtri/ui/components/dropdown-menu"
import {
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
} from "@kemxtri/ui/components/sidebar"
import { KemxtriMark } from "@kemxtri/ui/brand/kemxtri"

import { appInfoQuery } from "@/lib/ipc/queries"
import { useT } from "@/lib/i18n"

/**
 * The sidebar foot, dashboard-01 style: the app mark, name and version,
 * opening a menu to Settings and Help. Collapsed to icons, only the mark
 * shows (with the name as its tooltip).
 */
export function NavUser() {
  const t = useT()
  const { data: info } = useQuery(appInfoQuery)

  return (
    <SidebarMenu>
      <SidebarMenuItem>
        <DropdownMenu>
          <DropdownMenuTrigger
            render={
              <SidebarMenuButton
                size="lg"
                tooltip={t("nav.helpSettings")}
                aria-label="KEMXTRI Studio"
                className="cursor-pointer data-[slot=sidebar-menu-button]:p-1.5!"
              />
            }
          >
            <div className="flex size-8 shrink-0 items-center justify-center overflow-hidden rounded-full bg-muted">
              <KemxtriMark className="size-5" />
            </div>
            <div className="grid flex-1 text-left text-sm leading-tight group-data-[collapsible=icon]:hidden">
              <span className="truncate font-medium">KEMXTRI Studio</span>
              <span className="truncate text-xs text-muted-foreground">
                {info ? `v${info.version}` : ""}
              </span>
            </div>
            <IconSelector className="ml-auto size-4 group-data-[collapsible=icon]:hidden" />
          </DropdownMenuTrigger>
          <DropdownMenuContent
            side="right"
            align="end"
            className="w-56 rounded-lg"
          >
            <DropdownMenuItem render={<Link to="/help" />}>
              <IconHelp />
              {t("nav.help")}
            </DropdownMenuItem>
            <DropdownMenuItem render={<Link to="/settings" />}>
              <IconSettings />
              {t("nav.settings")}
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </SidebarMenuItem>
    </SidebarMenu>
  )
}
