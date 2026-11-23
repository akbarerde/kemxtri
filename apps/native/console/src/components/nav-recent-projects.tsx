import { useQuery } from "@tanstack/react-query"
import { Link, useParams } from "@tanstack/react-router"
import { IconFolder } from "@tabler/icons-react"
import {
  SidebarGroup,
  SidebarGroupLabel,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarMenuSkeleton,
} from "@workspace/ui/components/sidebar"

import { recentProjectsQuery } from "@/features/projects/queries"
import { useT } from "@/lib/i18n"

/** The most recently updated projects, for quick access. */
export function NavRecentProjects() {
  const { data, isPending, isError } = useQuery(recentProjectsQuery)
  const t = useT()
  const activeId = useParams({
    strict: false,
    select: (params) => params.projectId,
  })

  return (
    <SidebarGroup className="group-data-[collapsible=icon]:hidden">
      <SidebarGroupLabel>{t("nav.recentProjects")}</SidebarGroupLabel>
      <SidebarMenu>
        {isPending ? (
          Array.from({ length: 3 }, (_, i) => (
            <SidebarMenuItem key={i}>
              <SidebarMenuSkeleton showIcon />
            </SidebarMenuItem>
          ))
        ) : isError ? (
          <p className="px-2 text-xs text-muted-foreground">
            {t("nav.projectsUnavailable")}
          </p>
        ) : data.length === 0 ? (
          <p className="px-2 text-xs text-muted-foreground">
            {t("nav.noProjects")}
          </p>
        ) : (
          data.map((project) => (
            <SidebarMenuItem key={project.id}>
              <SidebarMenuButton
                isActive={project.id === activeId}
                render={
                  <Link
                    to="/projects/$projectId"
                    params={{ projectId: project.id }}
                  />
                }
              >
                <IconFolder />
                <span>{project.name}</span>
              </SidebarMenuButton>
            </SidebarMenuItem>
          ))
        )}
      </SidebarMenu>
    </SidebarGroup>
  )
}
