import { useEffect, useState } from "react"
import { useQuery } from "@tanstack/react-query"
import type { UseQueryResult } from "@tanstack/react-query"
import { Link, useLocation, useParams } from "@tanstack/react-router"
import { IconChevronRight, IconFolder, IconQrcode } from "@tabler/icons-react"
import {
  SidebarGroup,
  SidebarGroupLabel,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarMenuSkeleton,
  SidebarMenuSub,
  SidebarMenuSubButton,
  SidebarMenuSubItem,
  useSidebar,
} from "@workspace/ui/components/sidebar"
import { cn } from "@workspace/ui/lib/utils"

import { recentProjectsQuery } from "@/features/projects/queries"
import { useT } from "@/lib/i18n"
import type { ProjectDto } from "@/lib/ipc/bindings"

const projectPages = [
  { titleKey: "nav.overview", to: "/projects" },
  { titleKey: "nav.history", to: "/exports" },
] as const

/**
 * The Studio group: Projects, which opens to its Overview and History
 * pages plus the most recently updated projects, and the Registry.
 * Collapsed to icons, Projects links straight to the overview.
 */
export function NavStudio() {
  const pathname = useLocation({ select: (location) => location.pathname })
  const { state, isMobile } = useSidebar()
  const t = useT()
  const collapsed = !isMobile && state === "collapsed"
  const recent = useQuery(recentProjectsQuery)
  const activeId = useParams({
    strict: false,
    select: (params) => params.projectId,
  })
  // A project in the recent list lights up itself; any other project
  // page counts as the overview.
  const activeIsRecent =
    activeId !== undefined &&
    (recent.data ?? []).some((project) => project.id === activeId)

  const inProjects = projectPages.some((page) => pathname.startsWith(page.to))
  const [open, setOpen] = useState(inProjects)
  // Arriving on a project page from elsewhere shows where you are.
  useEffect(() => {
    if (inProjects) setOpen(true)
  }, [inProjects])

  return (
    <SidebarGroup>
      <SidebarGroupLabel>{t("nav.studio")}</SidebarGroupLabel>
      <SidebarMenu>
        <SidebarMenuItem>
          {collapsed ? (
            <SidebarMenuButton
              tooltip={t("nav.projects")}
              isActive={inProjects}
              render={<Link to="/projects" />}
            >
              <IconFolder />
              <span>{t("nav.projects")}</span>
            </SidebarMenuButton>
          ) : (
            <SidebarMenuButton
              aria-expanded={open}
              isActive={inProjects && !open}
              className="cursor-pointer"
              onClick={() => setOpen((value) => !value)}
            >
              <IconFolder />
              <span>{t("nav.projects")}</span>
              <IconChevronRight
                aria-hidden
                className={cn(
                  "ml-auto transition-transform duration-200",
                  open && "rotate-90"
                )}
              />
            </SidebarMenuButton>
          )}
          {open && (
            <SidebarMenuSub>
              {projectPages.map((page) => (
                <SidebarMenuSubItem key={page.to}>
                  <SidebarMenuSubButton
                    isActive={
                      pathname.startsWith(page.to) &&
                      !(page.to === "/projects" && activeIsRecent)
                    }
                    render={<Link to={page.to} />}
                  >
                    <span>{t(page.titleKey)}</span>
                  </SidebarMenuSubButton>
                </SidebarMenuSubItem>
              ))}
              <RecentProjects
                query={recent}
                activeId={activeId}
                unavailable={t("nav.projectsUnavailable")}
              />
            </SidebarMenuSub>
          )}
        </SidebarMenuItem>
        <SidebarMenuItem>
          <SidebarMenuButton
            tooltip={t("nav.codes")}
            isActive={pathname.startsWith("/codes")}
            render={<Link to="/codes" />}
          >
            <IconQrcode />
            <span>{t("nav.codes")}</span>
          </SidebarMenuButton>
        </SidebarMenuItem>
      </SidebarMenu>
    </SidebarGroup>
  )
}

/** The recent projects under Projects, after a divider. */
function RecentProjects({
  query,
  activeId,
  unavailable,
}: {
  query: UseQueryResult<Array<ProjectDto>>
  activeId: string | undefined
  unavailable: string
}) {
  if (query.isSuccess && query.data.length === 0) return null

  return (
    <>
      <li role="separator" className="my-1 h-px bg-sidebar-border" />
      {query.isPending ? (
        Array.from({ length: 3 }, (_, i) => (
          <SidebarMenuSubItem key={i}>
            <SidebarMenuSkeleton className="h-7" />
          </SidebarMenuSubItem>
        ))
      ) : query.isError ? (
        <li className="px-2 text-xs text-muted-foreground">{unavailable}</li>
      ) : (
        query.data.map((project) => (
          <SidebarMenuSubItem key={project.id}>
            <SidebarMenuSubButton
              isActive={project.id === activeId}
              render={
                <Link
                  to="/projects/$projectId"
                  params={{ projectId: project.id }}
                />
              }
            >
              <span>{project.name}</span>
            </SidebarMenuSubButton>
          </SidebarMenuSubItem>
        ))
      )}
    </>
  )
}
