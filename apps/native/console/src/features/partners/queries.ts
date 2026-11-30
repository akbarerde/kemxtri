import { queryOptions, useQueryClient } from "@tanstack/react-query"

import { api, useWriteMutation } from "@workspace/api-client"
import type { PartnerInput, PartnerKind } from "@workspace/api-client"

export function partnersQuery(kind: PartnerKind) {
  return queryOptions({
    // Asked even when the browser reports offline: the app decides itself.
    networkMode: "always",
    queryKey: ["partners", kind],
    queryFn: () => api.listPartners(kind),
  })
}

export function nextPartnerCodeQuery(kind: PartnerKind) {
  return queryOptions({
    networkMode: "always",
    queryKey: ["partners", kind, "next-code"],
    queryFn: () => api.nextPartnerCode(kind),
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
  return useWriteMutation({
    networkMode: "always",
    mutationFn: ({ id, input }: { id?: string; input: PartnerInput }) =>
      id ? api.updatePartner(id, input) : api.addPartner(kind, input),
    onSuccess,
  })
}

export function useSetPartnerActive() {
  const onSuccess = useInvalidatePartners()
  return useWriteMutation({
    networkMode: "always",
    mutationFn: ({ id, active }: { id: string; active: boolean }) =>
      api.setPartnerActive(id, active),
    onSuccess,
  })
}

export function useDeletePartners() {
  const onSuccess = useInvalidatePartners()
  return useWriteMutation({
    networkMode: "always",
    mutationFn: (ids: Array<string>) => api.deletePartners(ids),
    onSuccess,
  })
}
