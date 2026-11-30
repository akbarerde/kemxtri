import { queryOptions } from "@tanstack/react-query"
import { api } from "@workspace/api-client"

/** The inventory category whose items a wristband can be made of. */
export const MATERIAL_CATEGORY = "Material"

// Items and categories live on the server (Console's Inventory); Studio
// reads them while online to fill the material picker.
export const inventoryQuery = queryOptions({
  queryKey: ["inventory"],
  queryFn: () => api.listInventoryItems(),
  networkMode: "always",
})

export const inventoryCategoriesQuery = queryOptions({
  queryKey: ["inventory-categories"],
  queryFn: () => api.listInventoryCategories(),
  networkMode: "always",
})
