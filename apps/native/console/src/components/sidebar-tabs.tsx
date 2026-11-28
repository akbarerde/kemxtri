import { useState } from "react"
import { Link, useLocation } from "@tanstack/react-router"
import {
  IconBuildingWarehouse,
  IconHelp,
  IconMessageCircle,
  IconPalette,
  IconSettings,
} from "@tabler/icons-react"
import { buttonVariants } from "@workspace/ui/components/button"
import { useSidebar } from "@workspace/ui/components/sidebar"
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
 * The bar under the sidebar panel, on the app's frame: the Studio, ERP and
 * Chat tabs on the left (each opens its home page), Help and Settings on
 * the right. Icons only, each named by a tooltip. The active tab takes the
 * panel's color and hangs from its bottom edge, so the two read as one.
 * Collapsed to icons, the bar becomes a column and the current entries sit
 * on page-colored tiles.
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
  const tooltipSide = collapsed ? "right" : "top"

  const tabs = sidebarTabs.map((tab, index) => (
    <BarButton
      key={tab}
      first={index === 0}
      link={tabLinks[tab]}
      current={tab === active}
      page={tab === active && tabOwnsPage}
      attached={!collapsed}
      tooltipSide={tooltipSide}
    />
  ))
  const actions = actionLinks.map((link) => (
    <ActionButton
      key={link.to}
      link={link}
      current={actionActive(link)}
      tooltipSide={tooltipSide}
    />
  ))

  if (collapsed) {
    return (
      <div className="flex flex-col items-center gap-3 pt-2">
        <nav aria-label={t("nav.tabs")} className="flex flex-col gap-1">
          {tabs}
        </nav>
        <div className="flex flex-col gap-1">{actions}</div>
      </div>
    )
  }

  // The first tab is flush with the panel's left edge (the panel squares
  // that corner while it is active, see AppSidebar). In the narrow-window
  // sheet the panel has a margin, so the bar takes the same.
  return (
    <div className={cn("flex items-start justify-between", isMobile && "px-2")}>
      <nav aria-label={t("nav.tabs")} className="flex gap-2">
        {tabs}
      </nav>
      <div className="flex gap-1 pt-1">{actions}</div>
    </div>
  )
}

function BarButton({
  link,
  current,
  page,
  first = false,
  attached,
  tooltipSide,
}: {
  link: BarLink
  current: boolean
  page: boolean
  /** The leftmost tab: flush with the panel, no concave corner on its left. */
  first?: boolean
  /** A tab hanging from the panel above (the expanded bar). */
  attached: boolean
  tooltipSide: "top" | "right"
}) {
  const t = useT()
  const label = t(link.labelKey)
  // The active tab of the expanded bar shows its label next to the icon.
  const labeled = attached && current
  const className = cn(
    "relative flex size-8 items-center justify-center rounded-md text-sidebar-foreground/60 ring-sidebar-ring outline-hidden transition-colors hover:text-sidebar-foreground focus-visible:ring-2 [&_svg]:size-[18px]",
    current && "bg-background text-sidebar-foreground",
    attached && "h-9 rounded-t-none rounded-b-lg",
    // The active tab names itself; the others rely on a tooltip.
    labeled && "w-auto gap-1.5 px-3 text-sm font-medium",
    // Above the panel's shadow, so the seam does not show.
    attached && current && "z-10",
    // Concave corners where the tab meets the panel's bottom edge.
    attached &&
      current &&
      !first &&
      "before:pointer-events-none before:absolute before:top-0 before:-left-2 before:size-2 before:bg-[radial-gradient(circle_at_0_100%,transparent_0.5rem,var(--background)_0.5rem)]",
    attached &&
      current &&
      "after:pointer-events-none after:absolute after:top-0 after:-right-2 after:size-2 after:bg-[radial-gradient(circle_at_100%_100%,transparent_0.5rem,var(--background)_0.5rem)]"
  )

  if (labeled) {
    return (
      <Link
        to={link.to}
        aria-current={page ? "page" : undefined}
        className={className}
      >
        {link.icon}
        <span>{label}</span>
      </Link>
    )
  }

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
        className={className}
      >
        {link.icon}
      </TooltipTrigger>
      <TooltipContent side={tooltipSide}>{label}</TooltipContent>
    </Tooltip>
  )
}

/**
 * Help or Settings: a ghost button, so the open one is lit like a hovered
 * button, not like the active tab.
 */
function ActionButton({
  link,
  current,
  tooltipSide,
}: {
  link: BarLink
  current: boolean
  tooltipSide: "top" | "right"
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
            aria-current={current ? "page" : undefined}
          />
        }
        className={cn(
          buttonVariants({ variant: "ghost", size: "icon" }),
          "text-sidebar-foreground/60 [&_svg:not([class*='size-'])]:size-[18px]",
          current && "bg-muted text-foreground dark:bg-muted/50"
        )}
      >
        {link.icon}
      </TooltipTrigger>
      <TooltipContent side={tooltipSide}>{label}</TooltipContent>
    </Tooltip>
  )
}
