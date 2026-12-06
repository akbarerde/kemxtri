/**
 * The sidebar's tabs and the pages each one owns. The active tab follows
 * the current page; clicking a tab opens its home page.
 *
 * Pure module with no imports, so scratch checks can load it directly.
 */
export type SidebarTab = "erp" | "chat"

export const sidebarTabs: ReadonlyArray<SidebarTab> = ["erp", "chat"]

/** The page a tab opens. */
export const tabHome = {
  erp: "/erp",
  chat: "/chat",
} as const satisfies Record<SidebarTab, string>

/** The pages (and everything under them) each tab owns, besides `/`. */
const tabPaths: Record<SidebarTab, ReadonlyArray<string>> = {
  // Keep in sync with the modules in src/components/nav-erp.tsx.
  erp: [
    "/erp",
    "/customers",
    "/quotations",
    "/sales-orders",
    "/delivery-orders",
    "/invoices",
    "/payments-received",
    "/organizer-prices",
    "/organizer-verification",
    "/suppliers",
    "/purchase-orders",
    "/goods-receipts",
    "/bills",
    "/payments-made",
    "/inventory",
    "/stock-opname",
    "/cash-bank",
    "/expenses",
    "/accounts",
    "/journal",
    "/reports",
  ],
  chat: ["/chat"],
}

/**
 * The tab that owns `pathname`, or undefined for pages that belong to no
 * tab (Help, Settings, unknown paths).
 */
export function tabForPath(pathname: string): SidebarTab | undefined {
  const path = pathname.replace(/\/+$/, "") || "/"
  if (path === "/") return "erp"
  return sidebarTabs.find((tab) =>
    tabPaths[tab].some((root) => path === root || path.startsWith(`${root}/`))
  )
}
