import { useQuery } from "@tanstack/react-query"
import {
  IconCloud,
  IconCloudOff,
  IconCloudQuestion,
  IconRefresh,
} from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import {
  Popover,
  PopoverContent,
  PopoverTitle,
  PopoverTrigger,
} from "@workspace/ui/components/popover"
import {
  SidebarMenuButton,
  SidebarMenuItem,
} from "@workspace/ui/components/sidebar"

import { isMessageKey } from "@/lib/i18n/describe"
import { useT } from "@/lib/i18n"
import type { MessageKey } from "@/lib/i18n"

import {
  syncStatusQuery,
  useDiscardItem,
  useRetryItem,
  useSyncNow,
} from "./queries"

/**
 * The server's state at the sidebar's foot: online or offline, how many
 * items wait to be sent, and what the server refused (Retry or Discard).
 */
export function SyncStatus() {
  const t = useT()
  const { data } = useQuery(syncStatusQuery)
  const syncNow = useSyncNow()
  const retry = useRetryItem()
  const discard = useDiscardItem()

  const known = data?.checked ?? false
  const label = !data
    ? t("sync.checking")
    : !data.signedIn
      ? t("sync.signedOut")
      : !known
        ? t("sync.checking")
        : data.online
          ? t("sync.online")
          : t("sync.offline")
  const Icon = !known
    ? IconCloudQuestion
    : data?.online
      ? IconCloud
      : IconCloudOff
  const failed = data?.failed ?? []
  const pending = data?.pending ?? 0
  const count = pending + failed.length

  return (
    <SidebarMenuItem>
      <Popover>
        <PopoverTrigger
          render={
            <SidebarMenuButton
              tooltip={label}
              aria-label={t("sync.menu")}
              data-testid="sync-status"
              className="cursor-pointer"
            />
          }
        >
          <Icon
            className={
              data && known && !data.online ? "text-destructive" : undefined
            }
          />
          <span className="flex-1 truncate">{label}</span>
          {count > 0 && (
            <span
              data-testid="sync-count"
              className="rounded-full bg-muted px-1.5 text-xs tabular-nums"
            >
              {t.count(count)}
            </span>
          )}
        </PopoverTrigger>
        <PopoverContent side="top" align="start" className="w-80">
          <PopoverTitle>{t("sync.menu")}</PopoverTitle>
          <p className="text-muted-foreground" data-testid="sync-summary">
            {data && known && !data.online
              ? t("sync.offlineHint")
              : pending === 0 && failed.length === 0
                ? t("sync.allSent")
                : null}
            {pending > 0 && (
              <span className="block">
                {t("sync.pending", { count: pending })}
              </span>
            )}
          </p>
          {data?.lastSyncMs != null && (
            <p className="text-xs text-muted-foreground">
              {t("sync.lastSync", { time: t.dateTime(data.lastSyncMs) })}
            </p>
          )}
          {failed.length > 0 && (
            <div className="flex flex-col gap-2" data-testid="sync-failed">
              <p className="font-medium text-destructive">
                {t("sync.failedTitle")}
              </p>
              <p className="text-xs text-muted-foreground">
                {t("sync.failedHint")}
              </p>
              <ul className="flex max-h-60 flex-col gap-2 overflow-y-auto">
                {failed.map((item) => (
                  <li
                    key={item.id}
                    data-testid="sync-failed-item"
                    className="rounded-md border p-2"
                  >
                    <div className="text-xs font-medium">
                      {t(`sync.kind.${item.kind}` as MessageKey)} · {item.label}
                    </div>
                    <div className="text-xs break-words text-muted-foreground">
                      {isMessageKey(item.error) ? t(item.error) : item.error}
                    </div>
                    <div className="mt-2 flex gap-2">
                      <Button
                        size="sm"
                        variant="outline"
                        onClick={() => retry.mutate(item.id)}
                      >
                        {t("sync.retry")}
                      </Button>
                      <Button
                        size="sm"
                        variant="ghost"
                        onClick={() => discard.mutate(item.id)}
                      >
                        {t("sync.discard")}
                      </Button>
                    </div>
                  </li>
                ))}
              </ul>
            </div>
          )}
          <Button
            size="sm"
            variant="outline"
            disabled={syncNow.isPending}
            onClick={() => syncNow.mutate()}
          >
            <IconRefresh />
            {t("sync.now")}
          </Button>
        </PopoverContent>
      </Popover>
    </SidebarMenuItem>
  )
}
