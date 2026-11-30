import { queryOptions, useQueryClient } from "@tanstack/react-query"
import { listen } from "@tauri-apps/api/event"
import { useEffect } from "react"

import { commands } from "@/lib/ipc/bindings"

export const organizerSettingsQuery = queryOptions({
  queryKey: ["organizer", "settings"],
  queryFn: () => commands.organizerSettings(),
})

export const organizerPricesQuery = queryOptions({
  queryKey: ["organizer", "prices"],
  queryFn: () => commands.organizerPriceDraft(),
})

export function useOrganizerSyncEvents() {
  const queryClient = useQueryClient()
  useEffect(() => {
    let active = true
    const stop = listen("organizer-sync", () => {
      if (active)
        void queryClient.invalidateQueries({ queryKey: ["organizer"] })
    }).catch(() => undefined)
    return () => {
      active = false
      void stop.then((unlisten) => unlisten?.())
    }
  }, [queryClient])
}
