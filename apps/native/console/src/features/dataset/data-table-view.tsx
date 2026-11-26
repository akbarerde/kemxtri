import { useMemo, useState } from "react"
import { useQuery } from "@tanstack/react-query"
import { createColumnHelper, useTable } from "@tanstack/react-table"
import type { PaginationState } from "@tanstack/react-table"
import {
  IconChevronDown,
  IconFileExport,
  IconPencil,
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

import { FORMAT_LABEL_KEYS, FORMAT_NAMES } from "./column-format"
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
import { commands } from "@/lib/ipc/bindings"
import type { ColumnDto, ProjectDto, WristbandDto } from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { pickCsvSavePath } from "@/lib/ipc/files"
import { translate, useT } from "@/lib/i18n"
import type { T } from "@/lib/i18n"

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
const kindHint = (column: ColumnDto, t: T) => {
  if (column.kind.kind === "imported") return null
  const label = t(FORMAT_LABEL_KEYS[column.kind.kind])
  const name = column.name.toLowerCase()
  const said = [label, FORMAT_NAMES[column.kind.kind]].some((word) =>
    name.startsWith(word.toLowerCase())
  )
  return said ? null : label
}

function buildColumns(columns: ReadonlyArray<ColumnDto>, t: T) {
  return columnHelper.columns([
    columnHelper.accessor("no", {
      header: t("data.no"),
      cell: ({ getValue }) => t.count(getValue()),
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
            {kindHint(column, t) && (
              <span className="text-xs font-normal text-muted-foreground">
                {kindHint(column, t)}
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
        <RowActions label={t("data.actionsForRow", { n: row.original.no })}>
          <DropdownMenuItem
            onClick={() => {
              navigator.clipboard
                .writeText(row.original.cells.join("\t"))
                .then(() => toast.success(translate("data.rowCopied")))
                .catch(() => toast.error(translate("data.rowNotCopied")))
            }}
          >
            {t("data.copyRow")}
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
  /** Opens Edit Data; created data that is not locked only. */
  onEdit?: () => void
}

/** The wristband's rows, a page at a time, with CSV export. */
export function DataTableView({
  project,
  wristband,
  data,
  onReplace,
  onAddRows,
  onEdit,
}: DataTableViewProps) {
  const total = data.rowCount
  const t = useT()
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
  const columns = useMemo(
    () => buildColumns(data.columns, t),
    [data.columns, t]
  )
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
      ? t("data.importedFrom", { file: data.fileName ?? t("data.aFile") })
      : t("common.created")

  const exportCsv = () => {
    pickCsvSavePath(`${slug(project.name)}-${slug(wristband.name)}-data.csv`)
      .then(async (path) => {
        if (!path) return
        await commands.exportDataCsv(wristband.id, path)
        toast.success(translate("data.saved"))
      })
      .catch((error: unknown) => toast.error(commandErrorMessage(error)))
  }

  return (
    <section className="@container/data-table flex flex-col gap-4">
      <DataTableToolbar>
        <div className="flex flex-col gap-1">
          <h2 className="font-heading text-lg font-medium">
            {t("data.title")}
          </h2>
          <p className="text-sm text-muted-foreground tabular-nums">
            {source} · {t("data.rows", { count: total })} ·{" "}
            {t("data.columns", { count: data.columns.length })}
          </p>
        </div>
        <div className="flex items-center gap-2">
          <DataTableColumnsMenu table={table} />
          {onEdit && (
            <Button variant="outline" size="sm" onClick={onEdit}>
              <IconPencil data-icon="inline-start" />
              {t("common.edit")}
            </Button>
          )}
          {onAddRows && (
            <Button variant="outline" size="sm" onClick={onAddRows}>
              <IconRowInsertBottom data-icon="inline-start" />
              {t("data.addRows")}
            </Button>
          )}
          {onReplace && (
            <DropdownMenu>
              <DropdownMenuTrigger
                render={<Button variant="outline" size="sm" />}
              >
                {t("data.replaceData")}
                <IconChevronDown data-icon="inline-end" />
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end" className="w-44">
                <DropdownMenuItem onClick={() => onReplace("import")}>
                  {t("data.importFile")}
                </DropdownMenuItem>
                <DropdownMenuItem onClick={() => onReplace("create")}>
                  {t("data.createDataEllipsis")}
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
          )}
          <Button variant="outline" size="sm" onClick={exportCsv}>
            <IconFileExport data-icon="inline-start" />
            {t("data.exportCsv")}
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
            t("data.noRows")
          )
        }
      />
      <DataTablePagination
        table={table}
        pageSizes={PAGE_SIZES}
        summary={t("data.range", { first, last, total })}
      />
    </section>
  )
}
