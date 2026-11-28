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

import { formatMoney, formatQty } from "./format"
import { stockHistoryQuery } from "./queries"
import {
  DataTable,
  DataTablePagination,
} from "@/components/data-table/data-table"
import {
  DataTableToolbar,
  DataTableViews,
} from "@/components/data-table/data-table-toolbar"
import { dataTableFeatures } from "@/components/data-table/features"
import type { DataTableFeatures } from "@/components/data-table/features"
import { useT } from "@/lib/i18n"
import type { MessageKey, T } from "@/lib/i18n"
import type { MovementKindDto, StockMovementDto } from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"

const columnHelper = createColumnHelper<DataTableFeatures, StockMovementDto>()

const KIND_LABEL = {
  in: "inventory.stockIn",
  out: "inventory.stockOut",
  opname: "inventory.kindOpname",
  production: "inventory.kindProduction",
} as const satisfies Record<MovementKindDto, MessageKey>

/** The type filter: every movement, or one kind. */
const ALL = "all"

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
            {row.original.itemCode
              ? `${row.original.itemCode} · ${row.original.itemCategory}`
              : row.original.itemCategory}
          </span>
        </div>
      ),
    }),
    columnHelper.accessor("kind", {
      header: t("inventory.movement"),
      cell: ({ getValue }) => {
        const kind = getValue()
        return (
          <Badge variant={kind === "in" ? "secondary" : "outline"}>
            {t(KIND_LABEL[kind])}
          </Badge>
        )
      },
    }),
    columnHelper.accessor("quantity", {
      header: t("inventory.quantity"),
      cell: ({ getValue }) =>
        t.number(getValue() ?? 0, {
          signDisplay: "always",
          maximumFractionDigits: 3,
        }),
      meta: { className: "text-right tabular-nums" },
    }),
    columnHelper.accessor("balanceAfter", {
      header: t("inventory.balanceAfter"),
      cell: ({ getValue }) => formatQty(getValue(), t),
      meta: { className: "text-right tabular-nums" },
    }),
    columnHelper.accessor("unitCost", {
      header: t("inventory.unitCost"),
      cell: ({ getValue }) => formatMoney(getValue(), t),
      meta: { className: "text-right tabular-nums" },
    }),
    columnHelper.accessor("value", {
      header: t("inventory.value"),
      cell: ({ getValue }) => {
        const value = getValue() ?? 0
        return `${value < 0 ? "−" : value > 0 ? "+" : ""}${formatMoney(Math.abs(value), t)}`
      },
      meta: { className: "text-right tabular-nums" },
    }),
    columnHelper.accessor("reference", {
      header: t("inventory.reference"),
      cell: ({ getValue }) => (
        <span className="block max-w-56 min-w-16 wrap-anywhere whitespace-normal">
          {getValue() || "—"}
        </span>
      ),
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
  const [kind, setKind] = useState<MovementKindDto | typeof ALL>(ALL)
  const query = filter.trim().toLowerCase()
  const all = history.data ?? []
  const rows = useMemo(
    () =>
      (history.data ?? []).filter(
        (movement) =>
          (kind === ALL || movement.kind === kind) &&
          (movement.itemName.toLowerCase().includes(query) ||
            movement.itemCode.toLowerCase().includes(query) ||
            movement.itemCategory.toLowerCase().includes(query) ||
            movement.reference.toLowerCase().includes(query))
      ),
    [history.data, query, kind]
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
          <DataTableToolbar>
            <DataTableViews
              value={kind}
              onValueChange={(next) => {
                setKind(next)
                table.setPageIndex(0)
              }}
              views={[
                { value: ALL, label: t("common.all"), count: all.length },
                ...(Object.keys(KIND_LABEL) as Array<MovementKindDto>).map(
                  (value) => ({
                    value,
                    label: t(KIND_LABEL[value]),
                    count: all.filter((movement) => movement.kind === value)
                      .length,
                  })
                ),
              ]}
            />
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
          </DataTableToolbar>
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
