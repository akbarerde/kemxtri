import { useEffect, useState } from "react"
import { Link, useLocation } from "@tanstack/react-router"
import {
  IconBasket,
  IconChartBar,
  IconChevronRight,
  IconCoins,
  IconPackages,
  IconShoppingBag,
} from "@tabler/icons-react"
import {
  SidebarGroup,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarMenuSub,
  SidebarMenuSubButton,
  SidebarMenuSubItem,
  useSidebar,
} from "@kemxtri/ui/components/sidebar"
import { cn } from "@kemxtri/ui/lib/utils"

import { useT } from "@/lib/i18n"
import type { MessageKey } from "@/lib/i18n"

type InventorySection = "categories" | "history" | "held"

interface ErpPage {
  titleKey: MessageKey
  to: string
  /** For the Inventory page's sections (Items has none). */
  section?: InventorySection
}

interface ErpModule {
  labelKey: MessageKey
  icon: React.ReactNode
  pages: ReadonlyArray<ErpPage>
}

/**
 * The ERP, module by module. Inventory works; the other pages are "Soon"
 * and get built in stages (the ERP skeleton spec, removed from the tree in R-01; see git history).
 * A new top-level path here also belongs in the ERP tab's paths
 * (src/lib/sidebar-tabs.ts).
 */
const modules: ReadonlyArray<ErpModule> = [
  {
    labelKey: "nav.erp.sales",
    icon: <IconShoppingBag />,
    pages: [
      { titleKey: "nav.customer", to: "/customers" },
      { titleKey: "nav.quotation", to: "/quotations" },
      { titleKey: "nav.salesOrder", to: "/sales-orders" },
      { titleKey: "nav.deliveryOrder", to: "/delivery-orders" },
      { titleKey: "nav.invoice", to: "/invoices" },
      { titleKey: "nav.paymentReceived", to: "/payments-received" },
      { titleKey: "nav.organizerPrices", to: "/organizer-prices" },
      ...(import.meta.env.DEV
        ? [
            {
              titleKey: "nav.organizerVerification" as const,
              to: "/organizer-verification",
            },
          ]
        : []),
    ],
  },
  {
    labelKey: "nav.erp.purchasing",
    icon: <IconBasket />,
    pages: [
      { titleKey: "nav.supplier", to: "/suppliers" },
      { titleKey: "nav.purchaseOrder", to: "/purchase-orders" },
      { titleKey: "nav.goodsReceipt", to: "/goods-receipts" },
      { titleKey: "nav.bill", to: "/bills" },
      { titleKey: "nav.paymentMade", to: "/payments-made" },
    ],
  },
  {
    labelKey: "nav.inventory",
    icon: <IconPackages />,
    pages: [
      { titleKey: "inventory.items", to: "/inventory" },
      {
        titleKey: "inventory.categories",
        to: "/inventory",
        section: "categories",
      },
      {
        titleKey: "inventory.stockHistory",
        to: "/inventory",
        section: "history",
      },
      {
        titleKey: "inventory.heldProduction",
        to: "/inventory",
        section: "held",
      },
      { titleKey: "nav.stockOpname", to: "/stock-opname" },
    ],
  },
  {
    labelKey: "nav.erp.finance",
    icon: <IconCoins />,
    pages: [
      { titleKey: "nav.cashBank", to: "/cash-bank" },
      { titleKey: "nav.expense", to: "/expenses" },
      { titleKey: "nav.account", to: "/accounts" },
      { titleKey: "nav.journal", to: "/journal" },
    ],
  },
  {
    labelKey: "nav.erp.reports",
    icon: <IconChartBar />,
    pages: [
      { titleKey: "nav.report.sales", to: "/reports/sales" },
      { titleKey: "nav.report.purchasing", to: "/reports/purchasing" },
      { titleKey: "nav.report.stock", to: "/reports/stock" },
      { titleKey: "nav.report.profitLoss", to: "/reports/profit-loss" },
      { titleKey: "nav.report.balanceSheet", to: "/reports/balance-sheet" },
    ],
  },
]

/** The ERP tab: one menu per module, each opening to its pages. */
export function NavErp() {
  return (
    <SidebarGroup>
      <SidebarMenu>
        {modules.map((module) => (
          <ErpModuleItem key={module.labelKey} module={module} />
        ))}
      </SidebarMenu>
    </SidebarGroup>
  )
}

/**
 * A module that opens to its pages. It opens by itself when you arrive on
 * one of them; collapsed to icons, it links straight to its first page.
 */
function ErpModuleItem({ module }: { module: ErpModule }) {
  const location = useLocation()
  const { state, isMobile, setOpenMobile } = useSidebar()
  const t = useT()
  const collapsed = !isMobile && state === "collapsed"

  const section = location.search.section
  const isCurrent = (page: ErpPage) =>
    (location.pathname === page.to ||
      location.pathname.startsWith(`${page.to}/`)) &&
    (page.to !== "/inventory" || section === page.section)
  const inModule = module.pages.some(isCurrent)

  const [open, setOpen] = useState(inModule)
  // Arriving on one of its pages from elsewhere shows where you are.
  useEffect(() => {
    if (inModule) setOpen(true)
  }, [inModule])

  const label = t(module.labelKey)
  const first = module.pages[0]

  return (
    <SidebarMenuItem>
      {collapsed ? (
        <SidebarMenuButton
          tooltip={label}
          isActive={inModule}
          render={<Link to={first.to} />}
        >
          {module.icon}
          <span>{label}</span>
        </SidebarMenuButton>
      ) : (
        <SidebarMenuButton
          aria-expanded={open}
          isActive={inModule && !open}
          className="cursor-pointer"
          onClick={() => setOpen((value) => !value)}
        >
          {module.icon}
          <span>{label}</span>
          <IconChevronRight
            aria-hidden
            className={cn(
              "ml-auto transition-transform duration-200",
              open && "rotate-90"
            )}
          />
        </SidebarMenuButton>
      )}
      {!collapsed && open && (
        <SidebarMenuSub>
          {module.pages.map((page) => {
            const current = isCurrent(page)
            return (
              <SidebarMenuSubItem key={page.titleKey}>
                <SidebarMenuSubButton
                  isActive={current}
                  render={
                    <Link
                      to={page.to}
                      search={
                        page.to === "/inventory"
                          ? { section: page.section }
                          : undefined
                      }
                      activeOptions={{ exact: true, explicitUndefined: true }}
                      aria-current={current ? "page" : undefined}
                      onClick={() => {
                        if (isMobile) setOpenMobile(false)
                      }}
                    />
                  }
                >
                  {t(page.titleKey)}
                </SidebarMenuSubButton>
              </SidebarMenuSubItem>
            )
          })}
        </SidebarMenuSub>
      )}
    </SidebarMenuItem>
  )
}
