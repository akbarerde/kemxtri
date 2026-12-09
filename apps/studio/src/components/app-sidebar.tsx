import * as React from "react"
import { Link, useLocation } from "@tanstack/react-router"
import { IconDashboard, IconHelp, IconSettings } from "@tabler/icons-react"

import { NavMain } from "@/components/nav-main"
import { NavStudio } from "@/components/nav-studio"
import { NavUser } from "@/components/nav-user"
import { useT } from "@/lib/i18n"
import {
  Sidebar,
  SidebarContent,
  SidebarFooter,
  SidebarGroup,
  SidebarHeader,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarTrigger,
  useSidebar,
} from "@kemxtri/ui/components/sidebar"
import { KemxtriMark } from "@kemxtri/ui/brand/kemxtri"
import { cn } from "@kemxtri/ui/lib/utils"

const navMain = [
  { titleKey: "nav.dashboard", to: "/", icon: <IconDashboard /> },
] as const

export function AppSidebar({ ...props }: React.ComponentProps<typeof Sidebar>) {
  const { state, isMobile, setOpen } = useSidebar()
  const t = useT()
  const pathname = useLocation({ select: (location) => location.pathname })
  // A narrow window shows the sidebar as a full sheet, never as icons.
  const collapsed = !isMobile && state === "collapsed"

  return (
    <Sidebar collapsible="icon" {...props}>
      {/* A panel like the page (rounded, page color) on the app's frame
          (the sidebar color). */}
      <div
        className={cn(
          "flex min-h-0 flex-1 flex-col rounded-xl bg-background shadow-sm",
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
                <SidebarMenuButton
                  className="cursor-pointer data-[slot=sidebar-menu-button]:p-1.5!"
                  render={<Link to="/" />}
                >
                  <KemxtriMark className="size-5!" />
                  <span className="text-base font-semibold">
                    KEMXTRI Studio
                  </span>
                </SidebarMenuButton>
              )}
            </SidebarMenuItem>
          </SidebarMenu>
          {!collapsed && <SidebarTrigger className="size-8 cursor-pointer" />}
        </SidebarHeader>
        <SidebarContent>
          <NavMain items={navMain} />
          <NavStudio />
          <SidebarGroup className="mt-auto">
            <SidebarMenu>
              <SidebarMenuItem>
                <SidebarMenuButton
                  tooltip={t("nav.help")}
                  isActive={pathname.startsWith("/help")}
                  render={<Link to="/help" />}
                >
                  <IconHelp />
                  <span>{t("nav.help")}</span>
                </SidebarMenuButton>
              </SidebarMenuItem>
              <SidebarMenuItem>
                <SidebarMenuButton
                  tooltip={t("nav.settings")}
                  isActive={pathname.startsWith("/settings")}
                  render={<Link to="/settings" />}
                >
                  <IconSettings />
                  <span>{t("nav.settings")}</span>
                </SidebarMenuButton>
              </SidebarMenuItem>
            </SidebarMenu>
          </SidebarGroup>
        </SidebarContent>
        <SidebarFooter>
          <NavUser />
        </SidebarFooter>
      </div>
    </Sidebar>
  )
}
