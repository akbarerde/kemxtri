import { useEffect, useState } from "react"
import { Link, useLocation } from "@tanstack/react-router"
import { IconChevronRight, IconFolder, IconQrcode } from "@tabler/icons-react"
import {
  SidebarGroup,
  SidebarGroupLabel,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarMenuSub,
  SidebarMenuSubButton,
  SidebarMenuSubItem,
  useSidebar,
} from "@workspace/ui/components/sidebar"
import { cn } from "@workspace/ui/lib/utils"

import { useT } from "@/lib/i18n"

const projectPages = [
  { titleKey: "nav.overview", to: "/projects" },
  { titleKey: "nav.history", to: "/exports" },
] as const

/**
 * The Studio group: Projects, which opens to its Overview and History
 * pages, and the Code Registry. Collapsed to icons, Projects links
 * straight to the overview.
 */
export function NavStudio() {
  const pathname = useLocation({ select: (location) => location.pathname })
  const { state, isMobile } = useSidebar()
  const t = useT()
  const collapsed = !isMobile && state === "collapsed"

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
                    isActive={pathname.startsWith(page.to)}
                    render={<Link to={page.to} />}
                  >
                    <span>{t(page.titleKey)}</span>
                  </SidebarMenuSubButton>
                </SidebarMenuSubItem>
              ))}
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
