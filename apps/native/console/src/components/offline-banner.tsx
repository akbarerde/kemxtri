import { IconCloudOff } from "@tabler/icons-react"

import { useT } from "@/lib/i18n"
import { useOnline } from "@/lib/offline"

/** Shown while the server can't be reached: changes are paused. */
export function OfflineBanner() {
  const t = useT()
  const online = useOnline()
  if (online) return null
  return (
    <div
      role="status"
      className="flex shrink-0 items-center gap-2 border-b bg-amber-500/15 px-4 py-2 text-sm text-amber-900 lg:px-6 dark:text-amber-200"
    >
      <IconCloudOff className="size-4 shrink-0" aria-hidden />
      {t("offline.banner")}
    </div>
  )
}
