import { createFileRoute } from "@tanstack/react-router"

export const Route = createFileRoute("/inventory")({
  component: InventoryPage,
})

/** The Warehouse's inventory: an empty page, ready to be built on. */
function InventoryPage() {
  return (
    <div className="flex flex-1 flex-col gap-6 p-4 lg:p-6">
      <div className="flex flex-col gap-1">
        <h1 className="font-heading text-2xl font-semibold tracking-tight">
          Inventory
        </h1>
        <p className="text-sm text-muted-foreground">
          Stock kept in the warehouse.
        </p>
      </div>
    </div>
  )
}
