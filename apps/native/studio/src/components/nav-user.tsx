import { IconLogout, IconUserCircle } from "@tabler/icons-react"
import { useSession } from "@kemxtri/auth-client/session"
import { toast } from "sonner"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@kemxtri/ui/components/dropdown-menu"
import {
  SidebarFooter,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
} from "@kemxtri/ui/components/sidebar"

import { SyncStatus } from "@/features/sync/sync-status"
import { useT } from "@/lib/i18n"

/** The signed-in user (name, role) with Sign out, at the sidebar's foot. */
export function NavUser() {
  const { user, signOut, t: sessionT } = useSession()
  const t = useT()
  if (!user) return null

  return (
    <SidebarFooter>
      <SidebarMenu>
        <SyncStatus />
        <SidebarMenuItem>
          <DropdownMenu>
            <DropdownMenuTrigger
              render={
                <SidebarMenuButton
                  size="lg"
                  tooltip={user.name}
                  aria-label={t("user.menu")}
                  className="cursor-pointer"
                />
              }
            >
              <IconUserCircle />
              <span className="grid min-w-0 flex-1 text-left text-sm leading-tight">
                <span className="truncate font-medium">{user.name}</span>
                <span className="truncate text-xs text-muted-foreground">
                  {t(`user.role.${user.role}`)}
                </span>
              </span>
            </DropdownMenuTrigger>
            <DropdownMenuContent side="top" align="start" className="w-60">
              <DropdownMenuGroup>
                <DropdownMenuLabel className="font-normal">
                  <span className="block truncate text-sm font-medium">
                    {user.name}
                  </span>
                  <span className="block truncate text-xs text-muted-foreground">
                    {user.email}
                  </span>
                </DropdownMenuLabel>
              </DropdownMenuGroup>
              <DropdownMenuSeparator />
              <DropdownMenuItem
                onClick={() =>
                  void signOut().catch(() =>
                    toast.error(sessionT("session.signOutUnconfirmed"))
                  )
                }
              >
                <IconLogout />
                {t("user.signOut")}
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        </SidebarMenuItem>
      </SidebarMenu>
    </SidebarFooter>
  )
}
