import {
  queryOptions,
  useMutation,
  useQueryClient,
} from "@tanstack/react-query"

import { commands } from "@/lib/ipc/bindings"
import type { PartnerInput, PartnerKind } from "@/lib/ipc/bindings"

export function partnersQuery(kind: PartnerKind) {
  return queryOptions({
    // The Tauri database is local and remains available offline.
    networkMode: "always",
    queryKey: ["partners", kind],
    queryFn: () => commands.listPartners(kind),
  })
}

export function nextPartnerCodeQuery(kind: PartnerKind) {
  return queryOptions({
    networkMode: "always",
    queryKey: ["partners", kind, "next-code"],
    queryFn: () => commands.nextPartnerCode(kind),
    staleTime: 0,
    gcTime: 0,
  })
}

function useInvalidatePartners() {
  const client = useQueryClient()
  return () => client.invalidateQueries({ queryKey: ["partners"] })
}

export function useSavePartner(kind: PartnerKind) {
  const onSuccess = useInvalidatePartners()
  return useMutation({
    networkMode: "always",
    mutationFn: ({ id, input }: { id?: string; input: PartnerInput }) =>
      id ? commands.updatePartner(id, input) : commands.addPartner(kind, input),
    onSuccess,
  })
}

export function useSetPartnerActive() {
  const onSuccess = useInvalidatePartners()
  return useMutation({
    networkMode: "always",
    mutationFn: ({ id, active }: { id: string; active: boolean }) =>
      commands.setPartnerActive(id, active),
    onSuccess,
  })
}

export function useDeletePartners() {
  const onSuccess = useInvalidatePartners()
  return useMutation({
    networkMode: "always",
    mutationFn: (ids: Array<string>) => commands.deletePartners(ids),
    onSuccess,
  })
}
