import * as React from "react"
import { Link } from "@tanstack/react-router"
import {
  IconDashboard,
  IconFolder,
  IconHelp,
  IconHistory,
  IconQrcode,
  IconSettings,
} from "@tabler/icons-react"

import { AppInfoFooter } from "@/components/app-info-footer"
import { NavMain } from "@/components/nav-main"
import { NavRecentProjects } from "@/components/nav-recent-projects"
import { useT } from "@/lib/i18n"
import {
  Sidebar,
  SidebarContent,
  SidebarFooter,
  SidebarHeader,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarTrigger,
  useSidebar,
} from "@workspace/ui/components/sidebar"
import { KemxtriLogo, KemxtriMark } from "@workspace/ui/brand/kemxtri"

const navMain = [
  { titleKey: "nav.dashboard", to: "/", icon: <IconDashboard /> },
  { titleKey: "nav.projects", to: "/projects", icon: <IconFolder /> },
  { titleKey: "nav.exports", to: "/exports", icon: <IconHistory /> },
  { titleKey: "nav.codes", to: "/codes", icon: <IconQrcode /> },
] as const

const navSecondary = [
  { titleKey: "nav.help", to: "/help", icon: <IconHelp /> },
  { titleKey: "nav.settings", to: "/settings", icon: <IconSettings /> },
] as const

export function AppSidebar({ ...props }: React.ComponentProps<typeof Sidebar>) {
  const { state, isMobile, setOpen } = useSidebar()
  const t = useT()
  // A narrow window shows the sidebar as a full sheet, never as icons.
  const collapsed = !isMobile && state === "collapsed"

  return (
    <Sidebar collapsible="icon" {...props}>
      {/* Drags the window too (the logo, mark and toggle stay clickable).
          Expanded: the logo links to the dashboard and the toggle collapses
          the sidebar to icons. Collapsed: the mark opens it again. */}
      <SidebarHeader
        data-tauri-drag-region="deep"
        className="flex-row items-center gap-1"
      >
        <SidebarMenu className="min-w-0 flex-1">
          <SidebarMenuItem>
            {collapsed ? (
              <SidebarMenuButton
                tooltip={t("nav.openSidebar")}
                aria-label={t("nav.openSidebar")}
                className="cursor-pointer justify-center"
                onClick={() => setOpen(true)}
              >
                <KemxtriMark aria-hidden className="h-4! w-auto!" />
              </SidebarMenuButton>
            ) : (
              <SidebarMenuButton className="w-fit" render={<Link to="/" />}>
                <KemxtriLogo className="h-4! w-auto!" />
              </SidebarMenuButton>
            )}
          </SidebarMenuItem>
        </SidebarMenu>
        {!collapsed && <SidebarTrigger className="size-8 cursor-pointer" />}
      </SidebarHeader>
      <SidebarContent>
        <NavMain items={navMain} />
        <NavRecentProjects />
        <NavMain items={navSecondary} className="mt-auto" />
      </SidebarContent>
      <SidebarFooter>
        <AppInfoFooter />
      </SidebarFooter>
    </Sidebar>
  )
}
