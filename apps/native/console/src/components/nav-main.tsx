import { Link, useLocation } from "@tanstack/react-router"
import {
  SidebarGroup,
  SidebarGroupContent,
  SidebarGroupLabel,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
} from "@workspace/ui/components/sidebar"

import { useT } from "@/lib/i18n"
import type { MessageKey } from "@/lib/i18n"

/** The pages the sidebar links to directly. */
type NavPath =
  | "/"
  | "/inventory"
  | "/delivery-orders"
  | "/purchase-orders"
  | "/invoices"
  | "/quotations"
  | "/customers"
  | "/chat"
  | "/help"
  | "/settings"

/**
 * A group of pages, under a label when it has one. Collapsed to icons, each
 * shows its title as a tooltip.
 */
export function NavMain({
  label,
  items,
  className,
}: {
  label?: MessageKey
  items: ReadonlyArray<{
    titleKey: MessageKey
    to: NavPath
    icon?: React.ReactNode
  }>
  className?: string
}) {
  const pathname = useLocation({ select: (location) => location.pathname })
  const t = useT()

  return (
    <SidebarGroup className={className}>
      {label && <SidebarGroupLabel>{t(label)}</SidebarGroupLabel>}
      <SidebarGroupContent className="flex flex-col gap-2">
        <SidebarMenu>
          {items.map((item) => (
            <SidebarMenuItem key={item.to}>
              <SidebarMenuButton
                tooltip={t(item.titleKey)}
                isActive={
                  item.to === "/"
                    ? pathname === "/"
                    : pathname.startsWith(item.to)
                }
                render={<Link to={item.to} />}
              >
                {item.icon}
                <span>{t(item.titleKey)}</span>
              </SidebarMenuButton>
            </SidebarMenuItem>
          ))}
        </SidebarMenu>
      </SidebarGroupContent>
    </SidebarGroup>
  )
}
