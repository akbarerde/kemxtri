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
import { CategoryTable } from "@/features/inventory/category-table"
import { ItemDialog } from "@/features/inventory/item-dialog"
import {
  inventoryCategoriesQuery,
  inventoryQuery,
} from "@/features/inventory/queries"
import { StockHistory } from "@/features/inventory/stock-history"
import { HeldProduction } from "@/features/inventory/held-production"
import { useT } from "@/lib/i18n"

export const Route = createFileRoute("/inventory")({
  validateSearch: (
    search: Record<string, unknown>
  ): { section?: "categories" | "history" | "held" } =>
    search.section === "categories" ||
    search.section === "history" ||
    search.section === "held"
      ? { section: search.section }
      : {},
  loader: ({ context }) =>
    Promise.all([
      context.queryClient.ensureQueryData(inventoryQuery),
      context.queryClient.ensureQueryData(inventoryCategoriesQuery),
    ]),
  component: InventoryPage,
})

/** The warehouse's items by category; Material lists the wristband materials. */
function InventoryPage() {
  const { section } = Route.useSearch()
  const { data: items } = useSuspenseQuery(inventoryQuery)
  const { data: categories } = useSuspenseQuery(inventoryCategoriesQuery)
  const categoryNames = categories.map((category) => category.name)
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
      <div hidden={section !== undefined}>
        {items.length > 0 ? (
          <InventoryTable
            rows={items}
            itemCategories={categoryNames}
            action={addButton("sm")}
          />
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
      </div>
      {section === "categories" && <CategoryTable categories={categories} />}
      {section === "history" && <StockHistory />}
      {section === "held" && <HeldProduction />}
      <ItemDialog
        item={null}
        open={adding}
        onOpenChange={setAdding}
        categories={categoryNames}
      />
    </div>
  )
}
