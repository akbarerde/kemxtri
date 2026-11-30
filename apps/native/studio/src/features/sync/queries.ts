import {
  queryOptions,
  useMutation,
  useQueryClient,
} from "@tanstack/react-query"

import { commands } from "@/lib/ipc/bindings"

/** Online or offline, what waits to be sent, and what the server refused. */
export const syncStatusQuery = queryOptions({
  queryKey: ["sync-status"],
  queryFn: () => commands.syncStatus(),
  refetchInterval: 4000,
})

function useRefreshStatus() {
  const queryClient = useQueryClient()
  return () => queryClient.invalidateQueries({ queryKey: ["sync-status"] })
}

export function useSyncNow() {
  const refresh = useRefreshStatus()
  return useMutation({
    mutationFn: () => commands.syncNow(),
    onSettled: () => setTimeout(() => void refresh(), 1500),
  })
}

export function useRetryItem() {
  const refresh = useRefreshStatus()
  return useMutation({
    mutationFn: (id: number | null) => commands.syncRetry(id ?? 0),
    onSettled: () => setTimeout(() => void refresh(), 1500),
  })
}

export function useDiscardItem() {
  const refresh = useRefreshStatus()
  return useMutation({
    mutationFn: (id: number | null) => commands.syncDiscard(id ?? 0),
    onSettled: () => void refresh(),
  })
}
