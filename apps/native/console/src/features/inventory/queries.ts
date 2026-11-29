import {
  queryOptions,
  useMutation,
  useQueryClient,
} from "@tanstack/react-query"

import { commands } from "@/lib/ipc/bindings"
import type {
  CategoryDto,
  ItemDto,
  ItemInput,
  StockMovementInput,
} from "@/lib/ipc/bindings"

export const UOM_OPTIONS = [
  { value: "pcs", label: "Pcs" },
  { value: "sheet", label: "Sheet" },
  { value: "roll", label: "Roll" },
  { value: "pack", label: "Pack" },
  { value: "m", label: "m" },
  { value: "l", label: "L" },
  { value: "kg", label: "kg" },
]

/** Keep the label of a saved unit visible even when it is no longer offered. */
export function uomItems(current?: string) {
  return current && !UOM_OPTIONS.some(({ value }) => value === current)
    ? [...UOM_OPTIONS, { value: current, label: current }]
    : UOM_OPTIONS
}

/**
 * The category whose items are wristband materials. Category names are data:
 * the same in every UI language, compared without case.
 */
export const MATERIAL_CATEGORY = "Material"

/** The code the Add dialog proposes; fetched fresh each time it opens. */
export const nextItemCodeQuery = queryOptions({
  queryKey: ["inventory", "next-code"],
  queryFn: () => commands.nextInventoryItemCode(),
  staleTime: 0,
  gcTime: 0,
})

/** Every item, by category then name. */
export const inventoryQuery = queryOptions({
  queryKey: ["inventory"],
  queryFn: () => commands.listInventoryItems(),
})

export const stockHistoryQuery = queryOptions({
  // Under ["inventory"]: anything that changes stock refreshes it.
  queryKey: ["inventory", "history"],
  queryFn: () => commands.listInventoryStockMovements(),
})

export const inventoryCategoriesQuery = queryOptions({
  queryKey: ["inventory-categories"],
  queryFn: () => commands.listInventoryCategories(),
})

export function useSaveCategory() {
  const client = useQueryClient()
  return useMutation({
    mutationFn: ({
      originalName,
      input,
    }: {
      originalName?: string
      input: CategoryDto
    }) =>
      originalName
        ? commands.updateInventoryCategory(originalName, input)
        : commands.addInventoryCategory(input),
    onSuccess: () =>
      Promise.all([
        client.invalidateQueries({
          queryKey: inventoryCategoriesQuery.queryKey,
        }),
        client.invalidateQueries({ queryKey: inventoryQuery.queryKey }),
      ]),
  })
}

export function useDeleteCategories() {
  const client = useQueryClient()
  return useMutation({
    mutationFn: (names: Array<string>) =>
      commands.deleteInventoryCategories(names),
    onSuccess: () =>
      client.invalidateQueries({ queryKey: inventoryCategoriesQuery.queryKey }),
  })
}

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
  return () =>
    queryClient.invalidateQueries({ queryKey: inventoryQuery.queryKey })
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

export function useRecordStockMovement() {
  const invalidateItems = useInvalidate()
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: ({ id, input }: { id: string; input: StockMovementInput }) =>
      commands.recordInventoryStockMovement(id, input),
    onSuccess: () =>
      Promise.all([
        invalidateItems(),
        queryClient.invalidateQueries({ queryKey: stockHistoryQuery.queryKey }),
        queryClient.invalidateQueries({ queryKey: ["finance"] }),
      ]),
  })
}
