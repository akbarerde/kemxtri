import {
  queryOptions,
  useMutation,
  useQueryClient,
} from "@tanstack/react-query"

import { commands } from "@/lib/ipc/bindings"
import type { ItemDto, ItemInput } from "@/lib/ipc/bindings"

/**
 * The category whose items are wristband materials. Category names are data:
 * the same in every UI language, compared without case.
 */
export const MATERIAL_CATEGORY = "Material"

export const isMaterial = (item: ItemDto) =>
  item.category.trim().toLowerCase() === MATERIAL_CATEGORY.toLowerCase()

/** Every item, by category then name. */
export const inventoryQuery = queryOptions({
  queryKey: ["inventory"],
  queryFn: () => commands.listInventoryItems(),
})

/** The categories in use, each once (first spelling), in item order. */
export function categoriesOf(items: ReadonlyArray<ItemDto>): Array<string> {
  const seen = new Map<string, string>()
  for (const item of items) {
    const key = item.category.toLowerCase()
    if (!seen.has(key)) seen.set(key, item.category)
  }
  return [...seen.values()]
}

function useInvalidate() {
  const queryClient = useQueryClient()
  return () => queryClient.invalidateQueries({ queryKey: ["inventory"] })
}

export function useAddItem() {
  const onSuccess = useInvalidate()
  return useMutation({
    mutationFn: (input: ItemInput) => commands.addInventoryItem(input),
    onSuccess,
  })
}

export function useUpdateItem() {
  const onSuccess = useInvalidate()
  return useMutation({
    mutationFn: ({ id, input }: { id: string; input: ItemInput }) =>
      commands.updateInventoryItem(id, input),
    onSuccess,
  })
}

export function useDeleteItems() {
  const onSuccess = useInvalidate()
  return useMutation({
    mutationFn: (ids: Array<string>) => commands.deleteInventoryItems(ids),
    onSuccess,
  })
}
