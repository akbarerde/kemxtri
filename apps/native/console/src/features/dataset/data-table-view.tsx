import { useMemo, useState } from "react"
import { useQuery } from "@tanstack/react-query"
import { createColumnHelper, useTable } from "@tanstack/react-table"
import type { PaginationState } from "@tanstack/react-table"
import {
  IconChevronDown,
  IconFileExport,
  IconRowInsertBottom,
} from "@tabler/icons-react"
import { toast } from "sonner"
import { Button } from "@workspace/ui/components/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@workspace/ui/components/dropdown-menu"
import { Spinner } from "@workspace/ui/components/spinner"

import { FORMAT_LABELS, rowsLabel } from "./column-format"
import { rowsPageQuery } from "./queries"
import type { Data, DataRow } from "./queries"
import {
  DataTable,
  DataTablePagination,
} from "@/components/data-table/data-table"
import {
  DataTableColumnsMenu,
  DataTableToolbar,
  RowActions,
} from "@/components/data-table/data-table-toolbar"
import { dataTableFeatures } from "@/components/data-table/features"
import type { DataTableFeatures } from "@/components/data-table/features"
import { formatCount } from "@/lib/format"
import { commands } from "@/lib/ipc/bindings"
import type { ColumnDto, ProjectDto, WristbandDto } from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { pickCsvSavePath } from "@/lib/ipc/files"

/** Bigger pages than other tables: data runs to 100,000 rows. */
const PAGE_SIZES = [10, 20, 50, 100]

const columnHelper = createColumnHelper<DataTableFeatures, DataRow>()

/** A file name part: letters, digits and dashes. */
const slug = (text: string) =>
  text
    .trim()
    .replace(/[^0-9A-Za-z]+/g, "-")
    .replace(/^-|-$/g, "")
    .toLowerCase() || "data"

/** The column's format beside its name, unless the name already says it. */
const kindHint = (column: ColumnDto) => {
  if (column.kind.kind === "imported") return null
  const label = FORMAT_LABELS[column.kind.kind]
  return column.name.toLowerCase().startsWith(label.toLowerCase())
    ? null
    : label
}

function buildColumns(columns: ReadonlyArray<ColumnDto>) {
  return columnHelper.columns([
    columnHelper.accessor("no", {
      header: "No.",
      cell: ({ getValue }) => formatCount(getValue()),
      meta: {
        className: "w-20 tabular-nums",
        cellClassName: "text-muted-foreground",
      },
    }),
    ...columns.map((column, index) =>
      columnHelper.accessor((row) => row.cells[index] ?? "", {
        id: `c${index}`,
        header: () => (
          <span className="flex items-baseline gap-1.5">
            {column.name}
            {kindHint(column) && (
              <span className="text-xs font-normal text-muted-foreground">
                {kindHint(column)}
              </span>
            )}
          </span>
        ),
        cell: ({ getValue }) =>
          getValue() || <span className="text-muted-foreground">—</span>,
        meta: {
          label: column.name,
          cellClassName:
            column.kind.kind === "uid" || column.kind.kind === "sequential"
              ? "font-mono"
              : "",
        },
      })
    ),
    columnHelper.display({
      id: "actions",
      cell: ({ row }) => (
        <RowActions label={`Actions for row ${row.original.no}`}>
          <DropdownMenuItem
            onClick={() => {
              navigator.clipboard
                .writeText(row.original.cells.join("\t"))
                .then(() => toast.success("Row copied"))
                .catch(() => toast.error("Couldn't copy the row."))
            }}
          >
            Copy row
          </DropdownMenuItem>
        </RowActions>
      ),
      enableHiding: false,
      meta: { className: "w-px" },
    }),
  ])
}

interface DataTableViewProps {
  project: ProjectDto
  wristband: WristbandDto
  data: Data
  /** Opens the import (file chosen) or Create Data dialog; hidden when locked. */
  onReplace?: (how: "import" | "create") => void
  /** Picks a file whose rows go after the last row; imported data only. */
  onAddRows?: () => void
}

/** The wristband's rows, a page at a time, with CSV export. */
export function DataTableView({
  project,
  wristband,
  data,
  onReplace,
  onAddRows,
}: DataTableViewProps) {
  const total = data.rowCount
  const [pagination, setPagination] = useState<PaginationState>({
    pageIndex: 0,
    pageSize: 20,
  })
  // Keep the page in range when the data shrinks.
  const pageCount = Math.max(1, Math.ceil(total / pagination.pageSize))
  const page = {
    pageIndex: Math.min(pagination.pageIndex, pageCount - 1),
    pageSize: pagination.pageSize,
  }
  const rows = useQuery(
    rowsPageQuery(wristband.id, page.pageIndex, page.pageSize)
  )
  const columns = useMemo(() => buildColumns(data.columns), [data.columns])
  const table = useTable({
    features: dataTableFeatures,
    data: rows.data?.rows ?? [],
    columns,
    getRowId: (row) => String(row.no),
    manualPagination: true,
    rowCount: total,
    state: { pagination: page },
    // Updates start from the clamped page, not a page past the end.
    onPaginationChange: (updater) =>
      setPagination(typeof updater === "function" ? updater(page) : updater),
  })
  const first = total === 0 ? 0 : page.pageIndex * page.pageSize + 1
  const last = Math.min(total, (page.pageIndex + 1) * page.pageSize)
  const source =
    data.source === "imported"
      ? `Imported from ${data.fileName ?? "a file"}`
      : "Created"

  const exportCsv = () => {
    pickCsvSavePath(`${slug(project.name)}-${slug(wristband.name)}-data.csv`)
      .then(async (path) => {
        if (!path) return
        await commands.exportDataCsv(wristband.id, path)
        toast.success("Data saved")
      })
      .catch((error: unknown) => toast.error(commandErrorMessage(error)))
  }

  return (
    <section className="@container/data-table flex flex-col gap-4">
      <DataTableToolbar>
        <div className="flex flex-col gap-1">
          <h2 className="font-heading text-lg font-medium">Data</h2>
          <p className="text-sm text-muted-foreground tabular-nums">
            {source} · {rowsLabel(total)} · {data.columns.length}{" "}
            {data.columns.length === 1 ? "column" : "columns"}
          </p>
        </div>
        <div className="flex items-center gap-2">
          <DataTableColumnsMenu table={table} />
          {onAddRows && (
            <Button variant="outline" size="sm" onClick={onAddRows}>
              <IconRowInsertBottom data-icon="inline-start" />
              Add rows
            </Button>
          )}
          {onReplace && (
            <DropdownMenu>
              <DropdownMenuTrigger
                render={<Button variant="outline" size="sm" />}
              >
                Replace data
                <IconChevronDown data-icon="inline-end" />
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end" className="w-44">
                <DropdownMenuItem onClick={() => onReplace("import")}>
                  Import file…
                </DropdownMenuItem>
                <DropdownMenuItem onClick={() => onReplace("create")}>
                  Create Data…
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
          )}
          <Button variant="outline" size="sm" onClick={exportCsv}>
            <IconFileExport data-icon="inline-start" />
            Export CSV
          </Button>
        </div>
      </DataTableToolbar>
      <DataTable
        table={table}
        emptyMessage={
          rows.isError ? (
            commandErrorMessage(rows.error)
          ) : rows.isPending ? (
            <Spinner className="mx-auto" />
          ) : (
            "No rows."
          )
        }
      />
      <DataTablePagination
        table={table}
        pageSizes={PAGE_SIZES}
        summary={`${formatCount(first)}–${formatCount(last)} of ${formatCount(total)} rows`}
      />
    </section>
  )
}
