import type * as React from "react"
import { Link } from "@tanstack/react-router"
import { IconDashboard } from "@tabler/icons-react"

import { NavMain } from "@/components/nav-main"
import { NavProjects } from "@/components/nav-projects"
import { NavUser } from "@/components/nav-user"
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
} from "@kemxtri/ui/components/sidebar"
import { KemxtriLogo, KemxtriMark } from "@kemxtri/ui/brand/kemxtri"
import { cn } from "@kemxtri/ui/lib/utils"

const navMain = [
  { titleKey: "nav.dashboard", to: "/", icon: <IconDashboard /> },
] as const

export function AppSidebar({ ...props }: React.ComponentProps<typeof Sidebar>) {
  const { state, isMobile, setOpen } = useSidebar()
  const t = useT()
  // A narrow window shows the sidebar as a full sheet, never as icons.
  const collapsed = !isMobile && state === "collapsed"

  return (
    <Sidebar collapsible="icon" {...props}>
      {/* Transparent panel: the sidebar's own tint shows through, flat
          against the page background. */}
      <div
        className={cn(
          "flex min-h-0 flex-1 flex-col bg-transparent",
          isMobile && "m-2 mb-0"
        )}
      >
        {/* Drags the window too (the brand button and toggle stay clickable).
          Expanded: the brand links to the dashboard and the toggle collapses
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
          <NavProjects />
        </SidebarContent>
        <SidebarFooter>
          <NavUser />
        </SidebarFooter>
      </div>
    </Sidebar>
  )
}
