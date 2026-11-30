import { queryOptions, useQueryClient } from "@tanstack/react-query"

import { api, useWriteMutation } from "@workspace/api-client"
import type { OpnameInput } from "@workspace/api-client"

/** Every Stock Opname, newest first. Under ["inventory"], so stock changes refresh it. */
export const opnamesQuery = queryOptions({
  queryKey: ["inventory", "opnames"],
  queryFn: () => api.listInventoryOpnames(),
})

export const opnameQuery = (id: string) =>
  queryOptions({
    queryKey: ["inventory", "opnames", id],
    queryFn: () => api.getInventoryOpname(id),
  })

function useInvalidateInventory() {
  const queryClient = useQueryClient()
  return () => queryClient.invalidateQueries({ queryKey: ["inventory"] })
}

/** A new draft, numbered in this PC's local year. */
export function useCreateOpname() {
  const onSuccess = useInvalidateInventory()
  return useWriteMutation({
    mutationFn: (note: string) =>
      api.createInventoryOpname(note, -new Date().getTimezoneOffset()),
    onSuccess,
  })
}

export function useSaveOpname() {
  const onSuccess = useInvalidateInventory()
  return useWriteMutation({
    mutationFn: ({ id, input }: { id: string; input: OpnameInput }) =>
      api.saveInventoryOpname(id, input),
    onSuccess,
  })
}

/** Saves the counts, then posts them: stock moves by each difference. */
export function usePostOpname() {
  const onSuccess = useInvalidateInventory()
  const client = useQueryClient()
  return useWriteMutation({
    mutationFn: async ({
      id,
      input,
      onSaved,
    }: {
      id: string
      input: OpnameInput
      /** The counts are saved; posting follows (a failure there leaves them saved). */
      onSaved?: () => void
    }) => {
      await api.saveInventoryOpname(id, input)
      onSaved?.()
      await api.postInventoryOpname(id)
    },
    onSuccess: () =>
      Promise.all([
        onSuccess(),
        client.invalidateQueries({ queryKey: ["finance"] }),
      ]),
  })
}

export function useDeleteOpname() {
  const onSuccess = useInvalidateInventory()
  return useWriteMutation({
    mutationFn: (id: string) => api.deleteInventoryOpname(id),
    onSuccess,
  })
}
