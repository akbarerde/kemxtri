import { useState } from "react"
import { useSuspenseQuery } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"
import { IconPackages, IconPlus } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@workspace/ui/components/empty"

import { InventoryTable } from "@/features/inventory/inventory-table"
import { ItemDialog } from "@/features/inventory/item-dialog"
import {
  MATERIAL_CATEGORY,
  categoriesOf,
  inventoryQuery,
} from "@/features/inventory/queries"
import { useT } from "@/lib/i18n"

export const Route = createFileRoute("/inventory")({
  loader: ({ context }) => context.queryClient.ensureQueryData(inventoryQuery),
  component: InventoryPage,
})

/** The warehouse's items by category; Material lists the wristband materials. */
function InventoryPage() {
  const { data: items } = useSuspenseQuery(inventoryQuery)
  const [adding, setAdding] = useState(false)
  const t = useT()
  const addButton = (size: "sm" | "default") => (
    <Button size={size} onClick={() => setAdding(true)}>
      <IconPlus data-icon="inline-start" />
      {t("inventory.addItem")}
    </Button>
  )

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
      {items.length > 0 ? (
        <InventoryTable rows={items} action={addButton("sm")} />
      ) : (
        <Empty className="border">
          <EmptyHeader>
            <EmptyMedia variant="icon">
              <IconPackages />
            </EmptyMedia>
            <EmptyTitle>{t("inventory.emptyTitle")}</EmptyTitle>
            <EmptyDescription>
              {t("inventory.emptyDescription")}
            </EmptyDescription>
          </EmptyHeader>
          <EmptyContent>{addButton("default")}</EmptyContent>
        </Empty>
      )}
      <ItemDialog
        item={null}
        open={adding}
        onOpenChange={setAdding}
        categories={categoriesOf(items)}
        defaultCategory={items.length === 0 ? MATERIAL_CATEGORY : ""}
      />
    </div>
  )
}
