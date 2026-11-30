import { useMemo, useState } from "react"
import { createColumnHelper, useTable } from "@tanstack/react-table"
import { IconAlertTriangle, IconSearch, IconTrash } from "@tabler/icons-react"
import { toast } from "sonner"
import {
  AlertDialog,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@workspace/ui/components/alert-dialog"
import { Badge } from "@workspace/ui/components/badge"
import { Button } from "@workspace/ui/components/button"
import {
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuSeparator,
} from "@workspace/ui/components/dropdown-menu"
import {
  InputGroup,
  InputGroupAddon,
  InputGroupInput,
} from "@workspace/ui/components/input-group"
import { Spinner } from "@workspace/ui/components/spinner"

import { formatMoney, formatQty, stockStatus } from "./format"
import { ItemDialog } from "./item-dialog"
import { categoriesOf, useDeleteItems } from "./queries"
import { StockMovementDialog } from "./stock-movement-dialog"
import {
  DataTable,
  DataTablePagination,
} from "@/components/data-table/data-table"
import {
  DataTableColumnsMenu,
  DataTableToolbar,
  DataTableViews,
  RowActions,
  selectColumn,
} from "@/components/data-table/data-table-toolbar"
import { dataTableFeatures } from "@/components/data-table/features"
import type { DataTableFeatures } from "@/components/data-table/features"
import type { ItemDto, StockDirection } from "@workspace/api-client"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { translate, useT } from "@/lib/i18n"
import type { T } from "@/lib/i18n"

const columnHelper = createColumnHelper<DataTableFeatures, ItemDto>()

/** The "every category" view; category views are their lowercase names. */
const ALL = "\u0000all"

interface StockTarget {
  item: ItemDto
  direction: StockDirection
}

interface RowHandlers {
  onEdit: (row: ItemDto) => void
  onDelete: (rows: Array<ItemDto>) => void
  onMoveStock: (target: StockTarget) => void
}

function buildColumns({ onEdit, onDelete, onMoveStock }: RowHandlers, t: T) {
  return columnHelper.columns([
    selectColumn<ItemDto>(),
    columnHelper.accessor("code", {
      header: t("inventory.code"),
      cell: ({ getValue }) => (
        <span className="font-mono text-xs text-muted-foreground">
          {getValue()}
        </span>
      ),
    }),
    columnHelper.accessor("name", {
      header: t("inventory.item"),
      cell: ({ getValue }) => <span className="font-medium">{getValue()}</span>,
      enableHiding: false,
    }),
    columnHelper.accessor("category", {
      header: t("inventory.category"),
      cell: ({ getValue }) => (
        <Badge variant="outline" className="px-1.5 text-muted-foreground">
          {getValue()}
        </Badge>
      ),
    }),
    columnHelper.accessor("onHand", {
      header: t("inventory.onHand"),
      cell: ({ getValue }) => formatQty(getValue(), t),
      enableHiding: false,
      meta: { className: "text-right tabular-nums" },
    }),
    columnHelper.accessor("reserved", {
      header: t("inventory.reserved"),
      cell: ({ getValue }) => formatQty(getValue(), t),
      meta: { className: "text-right tabular-nums" },
    }),
    columnHelper.accessor("available", {
      header: t("inventory.available"),
      cell: ({ getValue }) => {
        const value = getValue() ?? 0
        return (
          <span className={value < 0 ? "text-destructive" : undefined}>
            {formatQty(value, t)}
          </span>
        )
      },
      meta: { className: "text-right tabular-nums" },
    }),
    columnHelper.accessor("uom", {
      header: t("inventory.uom"),
    }),
    columnHelper.accessor("avgCost", {
      header: t("inventory.avgCost"),
      cell: ({ getValue }) => formatMoney(getValue(), t),
      meta: { className: "text-right tabular-nums" },
    }),
    columnHelper.accessor("stockValue", {
      header: t("inventory.stockValue"),
      cell: ({ getValue }) => formatMoney(getValue(), t),
      meta: { className: "text-right tabular-nums" },
    }),
    columnHelper.accessor("specifications", {
      header: t("inventory.specifications"),
      cell: ({ getValue }) => getValue() || "—",
      meta: {
        cellClassName:
          "max-w-xs wrap-anywhere whitespace-pre-wrap text-muted-foreground",
      },
    }),
    columnHelper.display({
      id: "status",
      header: t("common.status"),
      cell: ({ row }) => <StockStatusBadge item={row.original} />,
    }),
    columnHelper.display({
      id: "actions",
      cell: ({ row }) => (
        <RowActions label={t("common.actionsFor", { name: row.original.name })}>
          <DropdownMenuGroup>
            <DropdownMenuItem
              onClick={() =>
                onMoveStock({ item: row.original, direction: "in" })
              }
            >
              {t("inventory.stockIn")}
            </DropdownMenuItem>
            <DropdownMenuItem
              disabled={(row.original.onHand ?? 0) <= 0}
              onClick={() =>
                onMoveStock({ item: row.original, direction: "out" })
              }
            >
              {t("inventory.stockOut")}
            </DropdownMenuItem>
          </DropdownMenuGroup>
          <DropdownMenuSeparator />
          <DropdownMenuGroup>
            <DropdownMenuItem onClick={() => onEdit(row.original)}>
              {t("common.editEllipsis")}
            </DropdownMenuItem>
            <DropdownMenuItem
              variant="destructive"
              onClick={() => onDelete([row.original])}
            >
              {t("common.delete")}
            </DropdownMenuItem>
          </DropdownMenuGroup>
        </RowActions>
      ),
      enableHiding: false,
      meta: { className: "w-px" },
    }),
  ])
}

interface InventoryTableProps {
  rows: Array<ItemDto>
  itemCategories: ReadonlyArray<string>
  /** A toolbar button, for example "Add Item". */
  action?: React.ReactNode
}

/** Every item with category views, a filter, row actions and pages. */
export function InventoryTable({
  rows,
  itemCategories,
  action,
}: InventoryTableProps) {
  const t = useT()
  const [requestedView, setView] = useState(ALL)
  const [filter, setFilter] = useState("")
  const [editing, setEditing] = useState<ItemDto | null>(null)
  const [stockTarget, setStockTarget] = useState<StockTarget | null>(null)
  const [toDelete, setToDelete] = useState<Array<ItemDto> | null>(null)
  const categories = useMemo(() => categoriesOf(rows), [rows])
  const view = categories.some(
    (category) => category.toLowerCase() === requestedView
  )
    ? requestedView
    : ALL
  const query = filter.trim().toLowerCase()
  const visible = useMemo(
    () =>
      rows.filter(
        (row) =>
          (view === ALL || row.category.toLowerCase() === view) &&
          (!query ||
            row.name.toLowerCase().includes(query) ||
            row.code.toLowerCase().includes(query))
      ),
    [rows, view, query]
  )
  const columns = useMemo(
    () =>
      buildColumns(
        {
          onEdit: setEditing,
          onDelete: setToDelete,
          onMoveStock: setStockTarget,
        },
        t
      ),
    [t]
  )
  const table = useTable({
    features: dataTableFeatures,
    data: visible,
    columns,
    getRowId: (row) => row.id,
    enableRowSelection: true,
    initialState: {
      pagination: { pageIndex: 0, pageSize: 10 },
      // Room for the stock columns; Customize Columns shows it again.
      columnVisibility: { specifications: false },
    },
  })
  const selected = table.getSelectedRowModel().rows.map((row) => row.original)
  // A new view or filter starts over: first page, nothing selected.
  const restart = () => {
    table.resetRowSelection()
    table.setPageIndex(0)
  }

  return (
    <div className="@container/data-table flex flex-col gap-4">
      <DataTableToolbar>
        <DataTableViews
          value={view}
          onValueChange={(next) => {
            setView(next)
            restart()
          }}
          views={[
            { value: ALL, label: t("common.all"), count: rows.length },
            ...categories.map((category) => ({
              value: category.toLowerCase(),
              label: category,
              count: rows.filter(
                (row) => row.category.toLowerCase() === category.toLowerCase()
              ).length,
            })),
          ]}
        />
        <div className="flex items-center gap-2">
          <InputGroup className="h-8 w-56">
            <InputGroupAddon>
              <IconSearch />
            </InputGroupAddon>
            <InputGroupInput
              aria-label={t("inventory.filter")}
              placeholder={t("inventory.filterPlaceholder")}
              value={filter}
              onChange={(event) => {
                setFilter(event.target.value)
                restart()
              }}
            />
          </InputGroup>
          {selected.length > 0 && (
            <Button
              variant="outline"
              size="sm"
              className="text-destructive"
              onClick={() => setToDelete(selected)}
            >
              <IconTrash data-icon="inline-start" />
              {t("common.deleteCount", { count: selected.length })}
            </Button>
          )}
          <DataTableColumnsMenu table={table} />
          {action}
        </div>
      </DataTableToolbar>
      <DataTable table={table} emptyMessage={t("inventory.noMatch")} />
      <DataTablePagination table={table} />
      {stockTarget && (
        <StockMovementDialog
          item={stockTarget.item}
          direction={stockTarget.direction}
          onClose={() => setStockTarget(null)}
        />
      )}
      <ItemDialog
        item={editing}
        open={editing !== null}
        onOpenChange={(open) => {
          if (!open) setEditing(null)
        }}
        categories={itemCategories}
      />
      <DeleteItemsDialog
        items={toDelete}
        onDone={(deleted) => {
          setToDelete(null)
          if (deleted) table.resetRowSelection()
        }}
      />
    </div>
  )
}

function DeleteItemsDialog({
  items,
  onDone,
}: {
  items: Array<ItemDto> | null
  onDone: (deleted: boolean) => void
}) {
  const remove = useDeleteItems()
  const t = useT()
  const list = items ?? []
  const single = list.length === 1 ? list[0] : null

  return (
    <AlertDialog
      open={items !== null}
      onOpenChange={(open) => {
        if (!open && !remove.isPending) onDone(false)
      }}
    >
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>
            {single ? t("inventory.deleteOne") : t("inventory.deleteMany")}
          </AlertDialogTitle>
          <AlertDialogDescription>
            {single
              ? t("common.deleteNamed", { name: single.name })
              : t("inventory.deleteManyQuestion", { count: list.length })}{" "}
            {t("inventory.deleteNote")}
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel disabled={remove.isPending}>
            {t("common.cancel")}
          </AlertDialogCancel>
          <Button
            type="button"
            variant="destructive"
            disabled={remove.isPending || list.length === 0}
            onClick={() =>
              remove.mutate(
                list.map((item) => item.id),
                {
                  onSuccess: () => {
                    toast.success(
                      single
                        ? translate("inventory.deletedOne", {
                            name: single.name,
                          })
                        : translate("inventory.deletedMany", {
                            count: list.length,
                          })
                    )
                    onDone(true)
                  },
                  onError: (error) => {
                    toast.error(commandErrorMessage(error))
                    onDone(false)
                  },
                }
              )
            }
          >
            {remove.isPending && <Spinner data-icon="inline-start" />}
            {t("common.delete")}
          </Button>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}

/** Out of stock, Low stock or In stock, by what is available. */
function StockStatusBadge({ item }: { item: ItemDto }) {
  const t = useT()
  switch (stockStatus(item)) {
    case "out":
      return <Badge variant="destructive">{t("inventory.outOfStock")}</Badge>
    case "low":
      return (
        <Badge variant="outline">
          <IconAlertTriangle data-icon="inline-start" />
          {t("inventory.lowStock")}
        </Badge>
      )
    case "in":
      return <Badge variant="secondary">{t("inventory.inStock")}</Badge>
  }
}
