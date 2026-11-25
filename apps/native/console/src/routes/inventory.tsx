import { createFileRoute } from "@tanstack/react-router"

import { useT } from "@/lib/i18n"

export const Route = createFileRoute("/inventory")({
  component: InventoryPage,
})

/** The Warehouse's inventory: an empty page, ready to be built on. */
function InventoryPage() {
  const t = useT()

  return (
    <div className="flex flex-1 flex-col gap-6 p-4 lg:p-6">
      <div className="flex flex-col gap-1">
        <h1 className="font-heading text-2xl font-semibold tracking-tight">
          {t("nav.inventory")}
        </h1>
        <p className="text-sm text-muted-foreground">
          {t("page.inventory.description")}
        </p>
      </div>
    </div>
  )
}
