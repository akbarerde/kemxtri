import { queryOptions, useQueryClient } from "@tanstack/react-query"
import { toast } from "sonner"

import { api, useServerMutation } from "@workspace/api-client"
import type { SalesKind } from "@workspace/api-client"
import { commandErrorMessage } from "@/lib/ipc/errors"

import { utcOffsetMinutes } from "./documents"

export function salesListQuery(kind: SalesKind) {
  return queryOptions({
    queryKey: ["sales", kind],
    networkMode: "always",
    queryFn: () => api.salesListDocuments(kind, utcOffsetMinutes()),
    refetchInterval: kind === "invoice" ? millisecondsUntilTomorrow : false,
  })
}

export function salesDocumentQuery(kind: SalesKind, id: string) {
  return queryOptions({
    queryKey: ["sales", kind, id],
    networkMode: "always",
    queryFn: () => api.salesGetDocument(kind, id, utcOffsetMinutes()),
    refetchInterval: kind === "invoice" ? millisecondsUntilTomorrow : false,
  })
}

function millisecondsUntilTomorrow() {
  const tomorrow = new Date()
  tomorrow.setHours(24, 0, 0, 100)
  return tomorrow.getTime() - Date.now()
}

export function useSalesMutation<T>() {
  const queryClient = useQueryClient()
  return useServerMutation((run: () => Promise<T>) => run(), {
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ["sales"] })
      void queryClient.invalidateQueries({ queryKey: ["finance"] })
    },
    onError: (error) => {
      // A save that went through before a later step failed moved the
      // document's version on: reload it, or the next save is a conflict.
      void queryClient.invalidateQueries({ queryKey: ["sales"] })
      toast.error(commandErrorMessage(error))
    },
  })
}
