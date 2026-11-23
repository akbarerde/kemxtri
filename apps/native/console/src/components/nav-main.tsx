import { Link, useLocation } from "@tanstack/react-router"
import {
  SidebarGroup,
  SidebarGroupContent,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
} from "@workspace/ui/components/sidebar"

/** The main pages. Collapsed to icons, each shows its title as a tooltip. */
export function NavMain({
  items,
}: {
  items: ReadonlyArray<{
    title: string
    to: "/" | "/projects"
    icon?: React.ReactNode
  }>
}) {
  const pathname = useLocation({ select: (location) => location.pathname })

  return (
    <SidebarGroup>
      <SidebarGroupContent className="flex flex-col gap-2">
        <SidebarMenu>
          {items.map((item) => (
            <SidebarMenuItem key={item.title}>
              <SidebarMenuButton
                tooltip={item.title}
                isActive={
                  item.to === "/"
                    ? pathname === "/"
                    : pathname.startsWith(item.to)
                }
                render={<Link to={item.to} />}
              >
                {item.icon}
                <span>{item.title}</span>
              </SidebarMenuButton>
            </SidebarMenuItem>
          ))}
        </SidebarMenu>
      </SidebarGroupContent>
    </SidebarGroup>
  )
}
