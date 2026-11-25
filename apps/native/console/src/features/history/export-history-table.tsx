import { useMemo, useState } from "react"
import { Link } from "@tanstack/react-router"
import { createColumnHelper, useTable } from "@tanstack/react-table"
import { IconSearch } from "@tabler/icons-react"
import { Badge } from "@workspace/ui/components/badge"
import {
  InputGroup,
  InputGroupAddon,
  InputGroupInput,
} from "@workspace/ui/components/input-group"

import {
  DataTable,
  DataTablePagination,
} from "@/components/data-table/data-table"
import {
  DataTableColumnsMenu,
  DataTableToolbar,
} from "@/components/data-table/data-table-toolbar"
import { dataTableFeatures } from "@/components/data-table/features"
import type { DataTableFeatures } from "@/components/data-table/features"
import type { HistoryRunDto, ScopeDto } from "@/lib/ipc/bindings"
import { formatCount, formatDateTime } from "@/lib/format"

const columnHelper = createColumnHelper<DataTableFeatures, HistoryRunDto>()

const SCOPE_LABEL: Record<ScopeDto, string> = {
  all: "All rows",
  newRows: "New rows only",
  reprint: "Reprint",
}

const range = (first: number, last: number) =>
  first === last
    ? formatCount(first)
    : `${formatCount(first)}–${formatCount(last)}`

/** A name, or "Deleted" (muted) when its project or wristband is gone. */
function NameOrDeleted({ name }: { name: string | null | undefined }) {
  return name ? (
    <span>{name}</span>
  ) : (
    <span className="text-muted-foreground italic">Deleted</span>
  )
}

const columns = columnHelper.columns([
  columnHelper.accessor("generatedAtMs", {
    header: "Generated",
    cell: ({ getValue }) => formatDateTime(getValue()),
    enableHiding: false,
    meta: { className: "tabular-nums whitespace-nowrap" },
  }),
  columnHelper.accessor("projectName", {
    header: "Project",
    cell: ({ row }) =>
      row.original.projectName ? (
        <Link
          to="/projects/$projectId"
          params={{ projectId: row.original.projectId }}
          className="underline-offset-4 hover:underline"
        >
          {row.original.projectName}
        </Link>
      ) : (
        <NameOrDeleted name={null} />
      ),
  }),
  columnHelper.accessor("wristbandName", {
    header: "Wristband",
    cell: ({ row }) =>
      row.original.wristbandName && row.original.projectName ? (
        <Link
          to="/projects/$projectId/wristbands/$wristbandId"
          params={{
            projectId: row.original.projectId,
            wristbandId: row.original.wristbandId,
          }}
          className="font-medium underline-offset-4 hover:underline"
        >
          {row.original.wristbandName}
        </Link>
      ) : (
        <NameOrDeleted name={row.original.wristbandName} />
      ),
    enableHiding: false,
  }),
  columnHelper.accessor("scope", {
    header: "Print",
    cell: ({ getValue }) => (
      <Badge variant="outline" className="px-1.5 text-muted-foreground">
        {SCOPE_LABEL[getValue()]}
      </Badge>
    ),
  }),
  columnHelper.display({
    id: "rows",
    header: "Rows",
    cell: ({ row }) => range(row.original.firstRow, row.original.lastRow),
    meta: { label: "Rows", className: "text-right tabular-nums" },
  }),
  columnHelper.display({
    id: "sheets",
    header: "Sheets",
    cell: ({ row }) =>
      `PAGE. ${range(row.original.firstSheet, row.original.lastSheet)}`,
    meta: { label: "Sheets", className: "tabular-nums whitespace-nowrap" },
  }),
  columnHelper.display({
    id: "sheetCount",
    header: "Sheet count",
    cell: ({ row }) =>
      formatCount(row.original.lastSheet - row.original.firstSheet + 1),
    meta: { label: "Sheet count", className: "text-right tabular-nums" },
  }),
])

const matches = (run: HistoryRunDto, query: string) =>
  `${run.projectName ?? "deleted"}\n${run.wristbandName ?? "deleted"}`
    .toLowerCase()
    .includes(query)

/** Every Generate run, newest first, with a name filter and pages. */
export function ExportHistoryTable({ rows }: { rows: Array<HistoryRunDto> }) {
  const [filter, setFilter] = useState("")
  const query = filter.trim().toLowerCase()
  const visible = useMemo(
    () => (query ? rows.filter((row) => matches(row, query)) : rows),
    [rows, query]
  )
  const table = useTable({
    features: dataTableFeatures,
    data: visible,
    columns,
    getRowId: (row) => row.id,
    initialState: { pagination: { pageIndex: 0, pageSize: 10 } },
  })

  return (
    <div className="@container/data-table flex flex-col gap-4">
      <DataTableToolbar>
        <InputGroup className="h-8 w-full max-w-72">
          <InputGroupAddon>
            <IconSearch />
          </InputGroupAddon>
          <InputGroupInput
            aria-label="Filter by project or wristband"
            placeholder="Filter by project or wristband…"
            value={filter}
            onChange={(event) => setFilter(event.target.value)}
          />
        </InputGroup>
        <DataTableColumnsMenu table={table} />
      </DataTableToolbar>
      <DataTable table={table} emptyMessage="No runs match the filter." />
      <DataTablePagination
        table={table}
        summary={`${formatCount(visible.length)} ${visible.length === 1 ? "run" : "runs"}`}
      />
    </div>
  )
}
