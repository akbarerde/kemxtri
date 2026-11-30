/**
 * The sidebar's tabs and the pages each one owns. Studio has the one tab;
 * the active tab follows the current page and clicking it opens its home page.
 *
 * Pure module with no imports, so scratch checks can load it directly.
 */
// Wider than the one tab on purpose: Studio has a single tab for now, and the
// shared sidebar code treats the tab as a value.
export type SidebarTab = "studio" | (string & {})

export const sidebarTabs: ReadonlyArray<SidebarTab> = ["studio"]

/** The page a tab opens. */
export const tabHome: Record<SidebarTab, "/"> = {
  studio: "/",
}

/** The pages (and everything under them) each tab owns, besides `/`. */
const tabPaths: Record<SidebarTab, ReadonlyArray<string>> = {
  studio: ["/projects", "/exports", "/codes"],
}

/**
 * The tab that owns `pathname`, or undefined for pages that belong to no
 * tab (Help, Settings, unknown paths).
 */
export function tabForPath(pathname: string): SidebarTab | undefined {
  const path = pathname.replace(/\/+$/, "") || "/"
  if (path === "/") return "studio"
  return sidebarTabs.find((tab) =>
    tabPaths[tab].some((root) => path === root || path.startsWith(`${root}/`))
  )
}
