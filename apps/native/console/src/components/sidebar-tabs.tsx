import { Fragment, useState } from "react"
import { Link, useLocation } from "@tanstack/react-router"
import {
  IconBuildingWarehouse,
  IconMessageCircle,
  IconPalette,
} from "@tabler/icons-react"
import { Separator } from "@workspace/ui/components/separator"
import {
  SidebarFooter,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
  useSidebar,
} from "@workspace/ui/components/sidebar"
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@workspace/ui/components/tooltip"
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
 * Studio, ERP and Chat as an icon bar at the foot of the sidebar; each opens
 * its home page and names itself in a tooltip. Expanded, a row with thin
 * dividers; collapsed to icons, a column.
 *
 * The active tab is always `aria-current="page"`: TanStack's Link sets that
 * value itself when the tab's home is the open page, so the other pages of
 * the tab use it too.
 */
export function SidebarTabs({ active }: { active: SidebarTab }) {
  const { state, isMobile } = useSidebar()
  const t = useT()
  const collapsed = !isMobile && state === "collapsed"

  if (collapsed) {
    return (
      <SidebarFooter className="border-t border-sidebar-border">
        <SidebarMenu aria-label={t("nav.tabs")}>
          {sidebarTabs.map((tab) => (
            <SidebarMenuItem key={tab}>
              <SidebarMenuButton
                tooltip={t(tabMeta[tab].labelKey)}
                isActive={tab === active}
                aria-current={tab === active ? "page" : undefined}
                render={<Link to={tabHome[tab]} />}
              >
                {tabMeta[tab].icon}
                <span>{t(tabMeta[tab].labelKey)}</span>
              </SidebarMenuButton>
            </SidebarMenuItem>
          ))}
        </SidebarMenu>
      </SidebarFooter>
    )
  }

  return (
    <SidebarFooter className="border-t border-sidebar-border py-1.5">
      <nav aria-label={t("nav.tabs")} className="flex items-center gap-1">
        {sidebarTabs.map((tab, index) => (
          <Fragment key={tab}>
            {index > 0 && (
              <Separator
                orientation="vertical"
                className="h-4 bg-sidebar-border data-vertical:self-center"
              />
            )}
            <Tooltip>
              <TooltipTrigger
                render={
                  <Link
                    to={tabHome[tab]}
                    aria-label={t(tabMeta[tab].labelKey)}
                    aria-current={tab === active ? "page" : undefined}
                  />
                }
                className={cn(
                  "flex size-8 items-center justify-center rounded-md text-sidebar-foreground/60 ring-sidebar-ring outline-hidden transition-colors hover:bg-sidebar-accent hover:text-sidebar-accent-foreground focus-visible:ring-2 [&_svg]:size-4",
                  tab === active &&
                    "bg-sidebar-accent text-sidebar-accent-foreground"
                )}
              >
                {tabMeta[tab].icon}
              </TooltipTrigger>
              <TooltipContent side="top">
                {t(tabMeta[tab].labelKey)}
              </TooltipContent>
            </Tooltip>
          </Fragment>
        ))}
      </nav>
    </SidebarFooter>
  )
}
