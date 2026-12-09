import { useQuery } from "@tanstack/react-query"
import { Link, useLocation } from "@tanstack/react-router"
import {
  IconFolder,
  IconFolderOpen,
  IconHistory,
  IconQrcode,
} from "@tabler/icons-react"
import {
  SidebarGroup,
  SidebarGroupLabel,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
  useSidebar,
} from "@kemxtri/ui/components/sidebar"

import { projectsQuery } from "@/features/projects/queries"
import { useT } from "@/lib/i18n"

/** How many projects Recent Projects lists. */
const RECENT_COUNT = 5

/**
 * The Projects section's pages (Overview, Code Registry, History) and, under
 * them, the projects changed most recently.
 */
export function NavProjects() {
  const pathname = useLocation({ select: (location) => location.pathname })
  const { state, isMobile } = useSidebar()
  const t = useT()
  const collapsed = !isMobile && state === "collapsed"
  const projects = useQuery(projectsQuery)

  const recent = [...(projects.data ?? [])]
    .sort((a, b) => (b.updatedAtMs ?? 0) - (a.updatedAtMs ?? 0))
    .slice(0, RECENT_COUNT)
  const openRecent = recent.find((project) =>
    isUnder(pathname, `/projects/${project.id}`)
  )

  const pages = [
    {
      titleKey: "nav.overview",
      to: "/projects",
      icon: <IconFolder />,
      // A project listed under Recent Projects lights its own entry.
      active: isUnder(pathname, "/projects") && !openRecent,
    },
    {
      titleKey: "nav.codeRegistry",
      to: "/code-registry",
      icon: <IconQrcode />,
      active: isUnder(pathname, "/code-registry"),
    },
    {
      titleKey: "nav.history",
      to: "/exports",
      icon: <IconHistory />,
      active: isUnder(pathname, "/exports"),
    },
  ] as const

  return (
    <>
      <SidebarGroup>
        <SidebarGroupLabel>{t("nav.projectsSection")}</SidebarGroupLabel>
        <SidebarMenu>
          {pages.map((page) => (
            <SidebarMenuItem key={page.to}>
              <SidebarMenuButton
                tooltip={t(page.titleKey)}
                isActive={page.active}
                render={<Link to={page.to} />}
              >
                {page.icon}
                <span>{t(page.titleKey)}</span>
              </SidebarMenuButton>
            </SidebarMenuItem>
          ))}
        </SidebarMenu>
      </SidebarGroup>
      {!collapsed && recent.length > 0 && (
        <SidebarGroup>
          <SidebarGroupLabel>{t("nav.recentProjects")}</SidebarGroupLabel>
          <SidebarMenu>
            {recent.map((project) => (
              <SidebarMenuItem key={project.id}>
                <SidebarMenuButton
                  isActive={project === openRecent}
                  render={
                    <Link
                      to="/projects/$projectId"
                      params={{ projectId: project.id }}
                    />
                  }
                >
                  <IconFolderOpen />
                  <span>{project.name}</span>
                </SidebarMenuButton>
              </SidebarMenuItem>
            ))}
          </SidebarMenu>
        </SidebarGroup>
      )}
    </>
  )
}

/** Whether `pathname` is `root` or a page under it. */
const isUnder = (pathname: string, root: string) =>
  pathname === root || pathname.startsWith(`${root}/`)
