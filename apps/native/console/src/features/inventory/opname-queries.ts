import {
  queryOptions,
  useMutation,
  useQueryClient,
} from "@tanstack/react-query"

import { commands } from "@/lib/ipc/bindings"
import type { OpnameInput } from "@/lib/ipc/bindings"

/** Every Stock Opname, newest first. Under ["inventory"], so stock changes refresh it. */
export const opnamesQuery = queryOptions({
  queryKey: ["inventory", "opnames"],
  queryFn: () => commands.listInventoryOpnames(),
})

export const opnameQuery = (id: string) =>
  queryOptions({
    queryKey: ["inventory", "opnames", id],
    queryFn: () => commands.getInventoryOpname(id),
  })

function useInvalidateInventory() {
  const queryClient = useQueryClient()
  return () => queryClient.invalidateQueries({ queryKey: ["inventory"] })
}

/** A new draft, numbered in this PC's local year. */
export function useCreateOpname() {
  const onSuccess = useInvalidateInventory()
  return useMutation({
    mutationFn: (note: string) =>
      commands.createInventoryOpname(note, -new Date().getTimezoneOffset()),
    onSuccess,
  })
}

export function useSaveOpname() {
  const onSuccess = useInvalidateInventory()
  return useMutation({
    mutationFn: ({ id, input }: { id: string; input: OpnameInput }) =>
      commands.saveInventoryOpname(id, input),
    onSuccess,
  })
}

/** Saves the counts, then posts them: stock moves by each difference. */
export function usePostOpname() {
  const onSuccess = useInvalidateInventory()
  const client = useQueryClient()
  return useMutation({
    mutationFn: async ({ id, input }: { id: string; input: OpnameInput }) => {
      await commands.saveInventoryOpname(id, input)
      await commands.postInventoryOpname(id)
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
  return useMutation({
    mutationFn: (id: string) => commands.deleteInventoryOpname(id),
    onSuccess,
  })
}
