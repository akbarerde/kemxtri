import * as React from "react"
import { Link } from "@tanstack/react-router"
import { IconDashboard, IconFolder } from "@tabler/icons-react"

import { AppInfoFooter } from "@/components/app-info-footer"
import { NavMain } from "@/components/nav-main"
import { NavRecentProjects } from "@/components/nav-recent-projects"
import { NewProjectDialog } from "@/features/projects/new-project-dialog"
import {
  Sidebar,
  SidebarContent,
  SidebarFooter,
  SidebarHeader,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
} from "@workspace/ui/components/sidebar"
import { KemxtriMark } from "@workspace/ui/brand/kemxtri"

const navMain = [
  { title: "Dashboard", to: "/", icon: <IconDashboard /> },
  { title: "Projects", to: "/projects", icon: <IconFolder /> },
] as const

export function AppSidebar({ ...props }: React.ComponentProps<typeof Sidebar>) {
  const [creating, setCreating] = React.useState(false)

  return (
    <Sidebar collapsible="offcanvas" {...props}>
      <SidebarHeader>
        <SidebarMenu>
          <SidebarMenuItem>
            <SidebarMenuButton
              className="data-[slot=sidebar-menu-button]:p-1.5!"
              render={<Link to="/" />}
            >
              <KemxtriMark aria-hidden className="h-5! w-auto!" />
              <span className="text-base font-semibold">KEMXTRI Console</span>
            </SidebarMenuButton>
          </SidebarMenuItem>
        </SidebarMenu>
      </SidebarHeader>
      <SidebarContent>
        <NavMain items={navMain} onNewProject={() => setCreating(true)} />
        <NavRecentProjects />
      </SidebarContent>
      <SidebarFooter>
        <AppInfoFooter />
      </SidebarFooter>
      <NewProjectDialog open={creating} onOpenChange={setCreating} />
    </Sidebar>
  )
}
