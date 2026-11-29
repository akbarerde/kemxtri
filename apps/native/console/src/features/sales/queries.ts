import {
  queryOptions,
  useMutation,
  useQueryClient,
} from "@tanstack/react-query"
import { toast } from "sonner"

import { commands } from "@/lib/ipc/bindings"
import type { SalesKind } from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"

import { utcOffsetMinutes } from "./documents"

export function salesListQuery(kind: SalesKind) {
  return queryOptions({
    queryKey: ["sales", kind],
    networkMode: "always",
    queryFn: () => commands.salesListDocuments(kind, utcOffsetMinutes()),
    refetchInterval: kind === "invoice" ? millisecondsUntilTomorrow : false,
  })
}

export function salesDocumentQuery(kind: SalesKind, id: string) {
  return queryOptions({
    queryKey: ["sales", kind, id],
    networkMode: "always",
    queryFn: () => commands.salesGetDocument(kind, id, utcOffsetMinutes()),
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
  return useMutation({
    networkMode: "always",
    mutationFn: (run: () => Promise<T>) => run(),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ["sales"] })
      void queryClient.invalidateQueries({ queryKey: ["finance"] })
    },
    onError: (error) => toast.error(commandErrorMessage(error)),
  })
}
