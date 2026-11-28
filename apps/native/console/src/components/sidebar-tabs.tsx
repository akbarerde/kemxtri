import { useState } from "react"
import { Link, useLocation } from "@tanstack/react-router"
import {
  IconBuildingWarehouse,
  IconMessageCircle,
  IconPalette,
} from "@tabler/icons-react"
import {
  SidebarGroup,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarSeparator,
  useSidebar,
} from "@workspace/ui/components/sidebar"
import { cn } from "@workspace/ui/lib/utils"

import { useT } from "@/lib/i18n"
import type { MessageKey } from "@/lib/i18n"
import { sidebarTabs, tabForPath, tabHome } from "@/lib/sidebar-tabs"
import type { SidebarTab } from "@/lib/sidebar-tabs"

const tabMeta: Record<
  SidebarTab,
  { labelKey: MessageKey; icon: React.ReactNode }
> = {
  studio: { labelKey: "nav.tab.studio", icon: <IconPalette /> },
  erp: { labelKey: "nav.tab.erp", icon: <IconBuildingWarehouse /> },
  chat: { labelKey: "nav.tab.chat", icon: <IconMessageCircle /> },
}

/**
 * The tab of the current page. Pages that belong to no tab (Help,
 * Settings) keep the tab you came from, Studio at first.
 */
export function useSidebarTab(): SidebarTab {
  const pathname = useLocation({ select: (location) => location.pathname })
  const routeTab = tabForPath(pathname)
  const [lastTab, setLastTab] = useState<SidebarTab>(routeTab ?? "studio")
  if (routeTab && routeTab !== lastTab) setLastTab(routeTab)
  return routeTab ?? lastTab
}

/**
 * Studio, ERP and Chat. Each opens its home page. Expanded, a segmented
 * row; collapsed to icons, three stacked buttons with tooltips.
 */
export function SidebarTabs({ active }: { active: SidebarTab }) {
  const { state, isMobile } = useSidebar()
  const t = useT()
  const collapsed = !isMobile && state === "collapsed"

  if (collapsed) {
    return (
      <>
        <SidebarGroup>
          <SidebarMenu aria-label={t("nav.tabs")}>
            {sidebarTabs.map((tab) => (
              <SidebarMenuItem key={tab}>
                <SidebarMenuButton
                  tooltip={t(tabMeta[tab].labelKey)}
                  isActive={tab === active}
                  aria-current={tab === active ? "true" : undefined}
                  render={<Link to={tabHome[tab]} />}
                >
                  {tabMeta[tab].icon}
                  <span>{t(tabMeta[tab].labelKey)}</span>
                </SidebarMenuButton>
              </SidebarMenuItem>
            ))}
          </SidebarMenu>
        </SidebarGroup>
        <SidebarSeparator />
      </>
    )
  }

  return (
    <SidebarGroup className="pb-0">
      <nav
        aria-label={t("nav.tabs")}
        className="grid grid-cols-3 gap-0.5 rounded-lg bg-sidebar-accent p-0.5"
      >
        {sidebarTabs.map((tab) => (
          <Link
            key={tab}
            to={tabHome[tab]}
            aria-current={tab === active ? "true" : undefined}
            className={cn(
              "flex h-7 min-w-0 items-center justify-center gap-1.5 rounded-md px-2 text-xs font-medium text-sidebar-foreground/70 ring-sidebar-ring outline-hidden transition-colors hover:text-sidebar-foreground focus-visible:ring-2 [&_svg]:size-4 [&_svg]:shrink-0",
              tab === active &&
                "bg-background text-sidebar-foreground shadow-sm"
            )}
          >
            {tabMeta[tab].icon}
            <span className="truncate">{t(tabMeta[tab].labelKey)}</span>
          </Link>
        ))}
      </nav>
    </SidebarGroup>
  )
}
