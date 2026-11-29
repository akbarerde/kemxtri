import { useState } from "react"
import { Link, useLocation } from "@tanstack/react-router"
import {
  IconBuildingWarehouse,
  IconCheck,
  IconHelp,
  IconMessageCircle,
  IconPalette,
  IconSettings,
} from "@tabler/icons-react"
import { buttonVariants } from "@workspace/ui/components/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@workspace/ui/components/dropdown-menu"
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

const settingsLink: BarLink = {
  to: "/settings",
  labelKey: "nav.settings",
  icon: <IconSettings />,
}

/** Help and Settings, on the right of the bar. */
const actionLinks: ReadonlyArray<BarLink> = [
  { to: "/help", labelKey: "nav.help", icon: <IconHelp /> },
  settingsLink,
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
 * the right. Icons only, each named by a tooltip (the active tab too). The
 * active tab takes the panel's color and hangs from its bottom edge, so the
 * two read as one. Collapsed to icons, the bar becomes a column of two
 * menu buttons: the tabs (showing the active tab) and Help and Settings
 * (showing the open one, else Settings).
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
  const openAction = actionLinks.find(actionActive)

  const tabs = sidebarTabs.map((tab, index) => (
    <BarButton
      key={tab}
      first={index === 0}
      link={tabLinks[tab]}
      current={tab === active}
      page={tab === active && tabOwnsPage}
    />
  ))
  const actions = actionLinks.map((link) => (
    <ActionButton key={link.to} link={link} current={actionActive(link)} />
  ))

  if (collapsed) {
    return (
      <div className="flex flex-col items-center gap-3 pt-2">
        <nav aria-label={t("nav.tabs")}>
          <BarMenu
            label={t(tabLinks[active].labelKey)}
            shown={tabLinks[active]}
            items={sidebarTabs.map((tab) => ({
              link: tabLinks[tab],
              checked: tab === active,
              page: tab === active && tabOwnsPage,
            }))}
            className={cn(tabClass, "bg-background text-sidebar-foreground")}
          />
        </nav>
        <BarMenu
          label={t("nav.helpSettings")}
          shown={openAction ?? settingsLink}
          items={actionLinks.map((link) => ({
            link,
            checked: actionActive(link),
            page: actionActive(link),
          }))}
          className={cn(
            actionClass,
            openAction && "bg-muted text-foreground dark:bg-muted/50"
          )}
        />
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

const tabClass =
  "relative flex size-8 items-center justify-center rounded-md text-sidebar-foreground/60 ring-sidebar-ring outline-hidden transition-colors hover:text-sidebar-foreground focus-visible:ring-2 [&_svg]:size-[18px]"

/** A tab of the expanded bar, hanging from the panel above. */
function BarButton({
  link,
  current,
  page,
  first = false,
}: {
  link: BarLink
  current: boolean
  page: boolean
  /** The leftmost tab: flush with the panel, no concave corner on its left. */
  first?: boolean
}) {
  const t = useT()
  const label = t(link.labelKey)
  const className = cn(
    tabClass,
    "h-9 w-10 rounded-t-none rounded-b-lg",
    // Above the panel's shadow, so the seam does not show.
    current && "z-10 bg-background text-sidebar-foreground",
    // Concave corners where the tab meets the panel's bottom edge.
    current &&
      !first &&
      "before:pointer-events-none before:absolute before:top-0 before:-left-2 before:size-2 before:bg-[radial-gradient(circle_at_0_100%,transparent_0.5rem,var(--background)_0.5rem)]",
    current &&
      "after:pointer-events-none after:absolute after:top-0 after:-right-2 after:size-2 after:bg-[radial-gradient(circle_at_100%_100%,transparent_0.5rem,var(--background)_0.5rem)]"
  )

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
      <TooltipContent side="top">{label}</TooltipContent>
    </Tooltip>
  )
}

/**
 * A menu button of the collapsed column: it shows one entry's icon (named
 * by its tooltip) and opens a menu of its entries, the open one checked.
 */
function BarMenu({
  label,
  shown,
  items,
  className,
}: {
  label: string
  shown: BarLink
  items: ReadonlyArray<{ link: BarLink; checked: boolean; page: boolean }>
  className: string
}) {
  const t = useT()

  return (
    <DropdownMenu>
      <Tooltip>
        <TooltipTrigger
          render={
            <DropdownMenuTrigger
              render={<button type="button" aria-label={label} />}
            />
          }
          className={cn("cursor-pointer", className)}
        >
          {shown.icon}
        </TooltipTrigger>
        <TooltipContent side="right">{label}</TooltipContent>
      </Tooltip>
      <DropdownMenuContent side="right" align="start" className="w-40">
        {items.map(({ link, checked, page }) => (
          <DropdownMenuItem
            key={link.to}
            render={
              <Link to={link.to} aria-current={page ? "page" : undefined} />
            }
          >
            {link.icon}
            <span className="flex-1">{t(link.labelKey)}</span>
            {checked && <IconCheck />}
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

/**
 * Help or Settings: a ghost button, so the open one is lit like a hovered
 * button, not like the active tab.
 */
const actionClass = cn(
  buttonVariants({ variant: "ghost", size: "icon" }),
  "text-sidebar-foreground/60 [&_svg:not([class*='size-'])]:size-[18px]"
)

function ActionButton({ link, current }: { link: BarLink; current: boolean }) {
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
          actionClass,
          current && "bg-muted text-foreground dark:bg-muted/50"
        )}
      >
        {link.icon}
      </TooltipTrigger>
      <TooltipContent side="top">{label}</TooltipContent>
    </Tooltip>
  )
}
