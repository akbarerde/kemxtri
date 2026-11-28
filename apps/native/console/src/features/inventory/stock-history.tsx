import { useMemo, useState } from "react"
import { useQuery } from "@tanstack/react-query"
import { createColumnHelper, useTable } from "@tanstack/react-table"
import { IconSearch } from "@tabler/icons-react"
import {
  Alert,
  AlertDescription,
  AlertTitle,
} from "@workspace/ui/components/alert"
import { Badge } from "@workspace/ui/components/badge"
import { Button } from "@workspace/ui/components/button"
import {
  InputGroup,
  InputGroupAddon,
  InputGroupInput,
} from "@workspace/ui/components/input-group"

import { stockHistoryQuery } from "./queries"
import {
  DataTable,
  DataTablePagination,
} from "@/components/data-table/data-table"
import { dataTableFeatures } from "@/components/data-table/features"
import type { DataTableFeatures } from "@/components/data-table/features"
import { useT } from "@/lib/i18n"
import type { T } from "@/lib/i18n"
import type { StockMovementDto } from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"

const columnHelper = createColumnHelper<DataTableFeatures, StockMovementDto>()

function buildColumns(t: T) {
  return columnHelper.columns([
    columnHelper.accessor("recordedAtMs", {
      header: t("inventory.recordedAt"),
      cell: ({ getValue }) => t.dateTime(getValue()),
      meta: { className: "tabular-nums" },
    }),
    columnHelper.accessor("itemName", {
      header: t("inventory.item"),
      cell: ({ row }) => (
        <div className="flex max-w-52 min-w-20 flex-col gap-0.5 wrap-anywhere whitespace-normal">
          <span className="font-medium">{row.original.itemName}</span>
          <span className="text-xs text-muted-foreground">
            {row.original.itemCategory}
          </span>
        </div>
      ),
    }),
    columnHelper.accessor("direction", {
      header: t("inventory.movement"),
      cell: ({ getValue }) =>
        getValue() === "in" ? (
          <Badge variant="secondary">{t("inventory.stockIn")}</Badge>
        ) : (
          <Badge variant="outline">{t("inventory.stockOut")}</Badge>
        ),
    }),
    columnHelper.accessor("quantity", {
      header: t("inventory.quantity"),
      cell: ({ row, getValue }) =>
        t.number(row.original.direction === "in" ? getValue() : -getValue(), {
          signDisplay: "always",
        }),
      meta: { className: "text-right tabular-nums" },
    }),
    columnHelper.accessor("balanceAfter", {
      header: t("inventory.balanceAfter"),
      cell: ({ getValue }) => t.count(getValue()),
      meta: { className: "text-right tabular-nums" },
    }),
    columnHelper.accessor("note", {
      header: t("inventory.note"),
      cell: ({ getValue }) => (
        <span className="block max-w-64 min-w-16 wrap-anywhere whitespace-normal text-muted-foreground">
          {getValue() || "—"}
        </span>
      ),
    }),
  ])
}

export function StockHistory() {
  const t = useT()
  const history = useQuery(stockHistoryQuery)
  const [filter, setFilter] = useState("")
  const query = filter.trim().toLowerCase()
  const rows = useMemo(
    () =>
      (history.data ?? []).filter(
        (movement) =>
          movement.itemName.toLowerCase().includes(query) ||
          movement.itemCategory.toLowerCase().includes(query)
      ),
    [history.data, query]
  )
  const columns = useMemo(() => buildColumns(t), [t])
  const table = useTable({
    features: dataTableFeatures,
    data: rows,
    columns,
    getRowId: (row) => row.id,
    enableRowSelection: false,
    initialState: { pagination: { pageIndex: 0, pageSize: 10 } },
  })

  return (
    <div className="@container/data-table flex flex-col gap-4">
      {history.isError && (
        <Alert variant="destructive" role="alert">
          <AlertTitle>{t("inventory.historyLoadFailed")}</AlertTitle>
          <AlertDescription>
            <p>{commandErrorMessage(history.error)}</p>
            <Button
              size="sm"
              variant="outline"
              disabled={history.isFetching}
              onClick={() => void history.refetch()}
            >
              {t("inventory.retry")}
            </Button>
          </AlertDescription>
        </Alert>
      )}
      {(!history.isError || history.data) && (
        <>
          <InputGroup className="h-8 w-64 max-w-full">
            <InputGroupAddon>
              <IconSearch />
            </InputGroupAddon>
            <InputGroupInput
              aria-label={t("inventory.filterHistory")}
              placeholder={t("inventory.filterHistoryPlaceholder")}
              value={filter}
              onChange={(event) => {
                setFilter(event.target.value)
                table.setPageIndex(0)
              }}
            />
          </InputGroup>
          <DataTable
            table={table}
            loadingRows={history.isPending ? 3 : 0}
            emptyMessage={t(
              history.data?.length
                ? "inventory.noMatchingMovements"
                : "inventory.noMovements"
            )}
          />
          {rows.length > 0 && (
            <DataTablePagination
              table={table}
              summary={t("inventory.movementCount", { count: rows.length })}
            />
          )}
        </>
      )}
    </div>
  )
}
