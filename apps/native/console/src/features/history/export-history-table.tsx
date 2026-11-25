import { useMemo, useState } from "react"
import { Link } from "@tanstack/react-router"
import { createColumnHelper, useTable } from "@tanstack/react-table"
import {
  IconRefresh,
  IconRowInsertBottom,
  IconSearch,
  IconStack2,
} from "@tabler/icons-react"
import { Badge } from "@workspace/ui/components/badge"
import { DropdownMenuItem } from "@workspace/ui/components/dropdown-menu"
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
  DataTableViews,
  RowActions,
  selectColumn,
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

const SCOPE_ICON: Record<ScopeDto, React.ReactNode> = {
  all: <IconStack2 />,
  newRows: <IconRowInsertBottom />,
  reprint: <IconRefresh />,
}

/** The view tabs: every run, or the runs of one print scope. */
type View = "every" | ScopeDto
const VIEWS: ReadonlyArray<View> = ["every", "all", "newRows", "reprint"]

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
  selectColumn<HistoryRunDto>(),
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
        {SCOPE_ICON[getValue()]}
        {SCOPE_LABEL[getValue()]}
      </Badge>
    ),
  }),
  columnHelper.display({
    id: "rows",
    header: "Rows",
    cell: ({ row }) => range(row.original.firstRow, row.original.lastRow),
    meta: { label: "Rows", className: "tabular-nums" },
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
    meta: { label: "Sheet count", className: "tabular-nums" },
  }),
  columnHelper.display({
    id: "actions",
    cell: ({ row }) => <RunActions run={row.original} />,
    enableHiding: false,
    meta: { className: "w-px" },
  }),
])

/** The ⋮ menu of a run: open its wristband or its data, while they exist. */
function RunActions({ run }: { run: HistoryRunDto }) {
  const label = `Actions for ${run.wristbandName ?? "a deleted wristband"}`
  if (!run.projectName || !run.wristbandName) {
    return (
      <RowActions label={label}>
        <DropdownMenuItem disabled>Open wristband</DropdownMenuItem>
        <DropdownMenuItem disabled>Open data</DropdownMenuItem>
      </RowActions>
    )
  }
  const params = { projectId: run.projectId, wristbandId: run.wristbandId }
  return (
    <RowActions label={label}>
      <DropdownMenuItem
        render={
          <Link
            to="/projects/$projectId/wristbands/$wristbandId"
            params={params}
          />
        }
      >
        Open wristband
      </DropdownMenuItem>
      <DropdownMenuItem
        render={
          <Link
            to="/projects/$projectId/wristbands/$wristbandId/data"
            params={params}
          />
        }
      >
        Open data
      </DropdownMenuItem>
    </RowActions>
  )
}

const matches = (run: HistoryRunDto, query: string) =>
  `${run.projectName ?? "deleted"}\n${run.wristbandName ?? "deleted"}`
    .toLowerCase()
    .includes(query)

/**
 * Every Generate run, newest first: print-scope views, a name filter,
 * selection and pages.
 */
export function ExportHistoryTable({ rows }: { rows: Array<HistoryRunDto> }) {
  const [view, setView] = useState<View>("every")
  const [filter, setFilter] = useState("")
  const query = filter.trim().toLowerCase()
  const named = useMemo(
    () => (query ? rows.filter((row) => matches(row, query)) : rows),
    [rows, query]
  )
  const visible = useMemo(
    () =>
      view === "every" ? named : named.filter((row) => row.scope === view),
    [named, view]
  )
  const table = useTable({
    features: dataTableFeatures,
    data: visible,
    columns,
    getRowId: (row) => row.id,
    enableRowSelection: true,
    initialState: { pagination: { pageIndex: 0, pageSize: 10 } },
  })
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
          views={VIEWS.map((value) => ({
            value,
            label: value === "every" ? "All" : SCOPE_LABEL[value],
            count:
              value === "every"
                ? named.length
                : named.filter((row) => row.scope === value).length,
          }))}
        />
        <div className="flex items-center gap-2">
          <InputGroup className="h-8 w-56">
            <InputGroupAddon>
              <IconSearch />
            </InputGroupAddon>
            <InputGroupInput
              aria-label="Filter by project or wristband"
              placeholder="Filter by project or wristband…"
              value={filter}
              onChange={(event) => {
                setFilter(event.target.value)
                restart()
              }}
            />
          </InputGroup>
          <DataTableColumnsMenu table={table} />
        </div>
      </DataTableToolbar>
      <DataTable table={table} emptyMessage="No runs match." />
      <DataTablePagination table={table} />
    </div>
  )
}
