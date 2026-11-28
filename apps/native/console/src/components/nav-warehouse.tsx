import { useState } from "react"
import { Link, useMatch } from "@tanstack/react-router"
import { IconChevronRight, IconPackages } from "@tabler/icons-react"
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

import { useT } from "@/lib/i18n"

const sections = [
  { section: "items", label: "inventory.items" },
  { section: "categories", label: "inventory.categories" },
  { section: "history", label: "inventory.stockHistory" },
] as const

export function NavWarehouse() {
  const match = useMatch({ from: "/inventory", shouldThrow: false })
  const { state, isMobile, setOpenMobile } = useSidebar()
  const [open, setOpen] = useState(true)
  const activeSection = match ? (match.search.section ?? "items") : undefined
  const collapsed = !isMobile && state === "collapsed"
  const t = useT()

  return (
    <SidebarGroup>
      <SidebarGroupLabel>{t("nav.warehouse")}</SidebarGroupLabel>
      <SidebarMenu>
        <SidebarMenuItem>
          {collapsed ? (
            <SidebarMenuButton
              tooltip={t("nav.inventory")}
              isActive={!!match}
              render={<Link to="/inventory" />}
            >
              <IconPackages />
              <span>{t("nav.inventory")}</span>
            </SidebarMenuButton>
          ) : (
            <SidebarMenuButton
              aria-expanded={open}
              isActive={!!match && !open}
              onClick={() => setOpen((value) => !value)}
            >
              <IconPackages />
              <span>{t("nav.inventory")}</span>
              <IconChevronRight
                aria-hidden
                className={open ? "ml-auto rotate-90" : "ml-auto"}
              />
            </SidebarMenuButton>
          )}
          {!collapsed && open && (
            <SidebarMenuSub>
              {sections.map(({ section, label }) => (
                <SidebarMenuSubItem key={section}>
                  <SidebarMenuSubButton
                    isActive={activeSection === section}
                    render={
                      <Link
                        to="/inventory"
                        activeOptions={{ exact: true, explicitUndefined: true }}
                        search={{
                          section: section === "items" ? undefined : section,
                        }}
                        aria-current={
                          activeSection === section ? "page" : undefined
                        }
                        onClick={() => {
                          if (isMobile) setOpenMobile(false)
                        }}
                      />
                    }
                  >
                    {t(label)}
                  </SidebarMenuSubButton>
                </SidebarMenuSubItem>
              ))}
            </SidebarMenuSub>
          )}
        </SidebarMenuItem>
      </SidebarMenu>
    </SidebarGroup>
  )
}
