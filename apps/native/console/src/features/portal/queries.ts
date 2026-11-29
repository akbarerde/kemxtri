import { queryOptions, useQueryClient } from "@tanstack/react-query"
import { listen } from "@tauri-apps/api/event"
import { useEffect } from "react"

import { commands } from "@/lib/ipc/bindings"

export const portalSettingsQuery = queryOptions({
  queryKey: ["portal", "settings"],
  queryFn: () => commands.portalSettings(),
})

export const portalPricesQuery = queryOptions({
  queryKey: ["portal", "prices"],
  queryFn: () => commands.portalPriceDraft(),
})

export function usePortalSyncEvents() {
  const queryClient = useQueryClient()
  useEffect(() => {
    let active = true
    const stop = listen("portal-sync", () => {
      if (active) void queryClient.invalidateQueries({ queryKey: ["portal"] })
    }).catch(() => undefined)
    return () => {
      active = false
      void stop.then((unlisten) => unlisten?.())
    }
  }, [queryClient])
}
