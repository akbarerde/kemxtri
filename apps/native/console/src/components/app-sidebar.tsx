import * as React from "react"
import { Link } from "@tanstack/react-router"
import {
  IconDashboard,
  IconFileDollar,
  IconFileInvoice,
  IconMessages,
  IconShoppingCart,
  IconTruckDelivery,
  IconUsers,
} from "@tabler/icons-react"

import { NavMain } from "@/components/nav-main"
import { NavStudio } from "@/components/nav-studio"
import { NavWarehouse } from "@/components/nav-warehouse"
import { SidebarTabs, useSidebarTab } from "@/components/sidebar-tabs"
import { useT } from "@/lib/i18n"
import {
  Sidebar,
  SidebarContent,
  SidebarHeader,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarTrigger,
  useSidebar,
} from "@workspace/ui/components/sidebar"
import { KemxtriLogo, KemxtriMark } from "@workspace/ui/brand/kemxtri"
import { cn } from "@workspace/ui/lib/utils"

const navMain = [
  { titleKey: "nav.dashboard", to: "/", icon: <IconDashboard /> },
] as const

const navDocuments = [
  {
    titleKey: "nav.deliveryOrder",
    to: "/delivery-orders",
    icon: <IconTruckDelivery />,
  },
  {
    titleKey: "nav.purchaseOrder",
    to: "/purchase-orders",
    icon: <IconShoppingCart />,
  },
  { titleKey: "nav.invoice", to: "/invoices", icon: <IconFileInvoice /> },
  { titleKey: "nav.quotation", to: "/quotations", icon: <IconFileDollar /> },
] as const

const navDatabase = [
  { titleKey: "nav.customer", to: "/customers", icon: <IconUsers /> },
] as const

const navChat = [
  { titleKey: "nav.chat", to: "/chat", icon: <IconMessages /> },
] as const

export function AppSidebar({ ...props }: React.ComponentProps<typeof Sidebar>) {
  const { state, isMobile, setOpen } = useSidebar()
  const t = useT()
  const tab = useSidebarTab()
  // A narrow window shows the sidebar as a full sheet, never as icons.
  const collapsed = !isMobile && state === "collapsed"

  return (
    <Sidebar collapsible="icon" {...props}>
      {/* A panel like the page (rounded, page color) on the app's frame
          (the sidebar color), with the tab bar under it on the frame. */}
      <div
        className={cn(
          "flex min-h-0 flex-1 flex-col rounded-xl bg-background shadow-sm",
          isMobile && "m-2 mb-0",
          // The active Studio tab hangs from this corner.
          tab === "studio" && !collapsed && "rounded-bl-none"
        )}
      >
        {/* Drags the window too (the logo, mark and toggle stay clickable).
          Expanded: the logo links to the dashboard and the toggle collapses
          the sidebar to icons. Collapsed: the mark opens it again. */}
        <SidebarHeader
          data-tauri-drag-region="deep"
          className="flex-row items-center gap-1"
        >
          <SidebarMenu className="min-w-0 flex-1">
            <SidebarMenuItem>
              {collapsed ? (
                <SidebarMenuButton
                  tooltip={t("nav.openSidebar")}
                  aria-label={t("nav.openSidebar")}
                  className="cursor-pointer justify-center"
                  onClick={() => setOpen(true)}
                >
                  <KemxtriMark aria-hidden className="h-4! w-auto!" />
                </SidebarMenuButton>
              ) : (
                <SidebarMenuButton className="w-fit" render={<Link to="/" />}>
                  <KemxtriLogo className="h-4! w-auto!" />
                </SidebarMenuButton>
              )}
            </SidebarMenuItem>
          </SidebarMenu>
          {!collapsed && <SidebarTrigger className="size-8 cursor-pointer" />}
        </SidebarHeader>
        <SidebarContent>
          {tab === "studio" && (
            <>
              <NavMain items={navMain} />
              <NavStudio />
            </>
          )}
          {tab === "erp" && (
            <>
              <NavWarehouse />
              <NavMain label="nav.documents" items={navDocuments} />
              <NavMain label="nav.database" items={navDatabase} />
            </>
          )}
          {tab === "chat" && <NavMain items={navChat} />}
        </SidebarContent>
      </div>
      <SidebarTabs active={tab} />
    </Sidebar>
  )
}
