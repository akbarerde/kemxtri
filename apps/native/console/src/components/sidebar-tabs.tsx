import { Fragment, useState } from "react"
import { Link, useLocation } from "@tanstack/react-router"
import {
  IconBuildingWarehouse,
  IconHelp,
  IconMessageCircle,
  IconPalette,
  IconSettings,
} from "@tabler/icons-react"
import { Separator } from "@workspace/ui/components/separator"
import {
  SidebarFooter,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarSeparator,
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

interface BarLink {
  to: "/" | "/inventory" | "/chat" | "/help" | "/settings"
  labelKey: MessageKey
  icon: React.ReactNode
}

const tabLinks: Record<SidebarTab, BarLink> = {
  studio: {
    to: tabHome.studio,
    labelKey: "nav.tab.studio",
    icon: <IconPalette />,
  },
  erp: {
    to: tabHome.erp,
    labelKey: "nav.tab.erp",
    icon: <IconBuildingWarehouse />,
  },
  chat: {
    to: tabHome.chat,
    labelKey: "nav.tab.chat",
    icon: <IconMessageCircle />,
  },
}

/** Help and Settings, on the right of the bar. */
const actionLinks: ReadonlyArray<BarLink> = [
  { to: "/help", labelKey: "nav.help", icon: <IconHelp /> },
  { to: "/settings", labelKey: "nav.settings", icon: <IconSettings /> },
]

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
 * The bar at the foot of the sidebar: the Studio, ERP and Chat tabs on the
 * left (each opens its home page), Help and Settings on the right. Icons
 * only, each named by a tooltip; the current one sits on a tile. Collapsed
 * to icons, the bar becomes a column.
 *
 * The entry that owns the open page is `aria-current="page"` (TanStack's
 * Link sets that value itself when its target is the open page, so the
 * other pages of a tab use it too).
 */
export function SidebarTabs({ active }: { active: SidebarTab }) {
  const pathname = useLocation({ select: (location) => location.pathname })
  const { state, isMobile } = useSidebar()
  const t = useT()
  const collapsed = !isMobile && state === "collapsed"
  const actionActive = (link: BarLink) => pathname.startsWith(link.to)
  // On Help and Settings the last tab stays lit, but that page is not its.
  const tabOwnsPage = tabForPath(pathname) !== undefined

  if (collapsed) {
    const item = (link: BarLink, current: boolean, page = current) => (
      <SidebarMenuItem key={link.to}>
        <SidebarMenuButton
          tooltip={t(link.labelKey)}
          isActive={current}
          aria-current={page ? "page" : undefined}
          render={<Link to={link.to} />}
        >
          {link.icon}
          <span>{t(link.labelKey)}</span>
        </SidebarMenuButton>
      </SidebarMenuItem>
    )
    return (
      <SidebarFooter>
        <SidebarMenu aria-label={t("nav.tabs")}>
          {sidebarTabs.map((tab) =>
            item(tabLinks[tab], tab === active, tab === active && tabOwnsPage)
          )}
        </SidebarMenu>
        <SidebarSeparator className="mx-0" />
        <SidebarMenu>
          {actionLinks.map((link) => item(link, actionActive(link)))}
        </SidebarMenu>
      </SidebarFooter>
    )
  }

  return (
    <SidebarFooter className="flex-row items-center justify-between">
      <nav aria-label={t("nav.tabs")} className="flex items-center gap-1">
        {sidebarTabs.map((tab, index) => (
          <Fragment key={tab}>
            {index > 0 && <BarDivider />}
            <BarButton
              link={tabLinks[tab]}
              current={tab === active}
              page={tab === active && tabOwnsPage}
            />
          </Fragment>
        ))}
      </nav>
      <div className="flex items-center gap-1">
        {actionLinks.map((link) => (
          <BarButton
            key={link.to}
            link={link}
            current={actionActive(link)}
            page={actionActive(link)}
          />
        ))}
      </div>
    </SidebarFooter>
  )
}

function BarDivider() {
  return (
    <Separator
      orientation="vertical"
      className="h-4 bg-sidebar-border data-vertical:self-center"
    />
  )
}

function BarButton({
  link,
  current,
  page,
}: {
  link: BarLink
  current: boolean
  page: boolean
}) {
  const t = useT()
  const label = t(link.labelKey)

  return (
    <Tooltip>
      <TooltipTrigger
        render={
          <Link
            to={link.to}
            aria-label={label}
            aria-current={page ? "page" : undefined}
          />
        }
        className={cn(
          "flex size-8 items-center justify-center rounded-md text-sidebar-foreground/60 ring-sidebar-ring outline-hidden transition-colors hover:text-sidebar-foreground focus-visible:ring-2 [&_svg]:size-[18px]",
          current && "bg-sidebar-accent text-sidebar-foreground"
        )}
      >
        {link.icon}
      </TooltipTrigger>
      <TooltipContent side="top">{label}</TooltipContent>
    </Tooltip>
  )
}
