import { useMemo, useState } from "react"
import { useQuery } from "@tanstack/react-query"
import { createColumnHelper, useTable } from "@tanstack/react-table"
import type { PaginationState } from "@tanstack/react-table"
import { IconFileExport } from "@tabler/icons-react"
import { toast } from "sonner"
import { Button } from "@workspace/ui/components/button"
import { DropdownMenuItem } from "@workspace/ui/components/dropdown-menu"
import { Spinner } from "@workspace/ui/components/spinner"

import { recordsPageQuery } from "./queries"
import type { Dataset, RecordRow } from "./queries"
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
import type { ProjectDto, WristbandDto } from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { pickCsvSavePath } from "@/lib/ipc/files"
import { formatCount } from "@/lib/format"

/** Bigger pages than other tables: code lists run to 100,000 records. */
const CODE_PAGE_SIZES = [10, 20, 50, 100]

const columnHelper = createColumnHelper<DataTableFeatures, RecordRow>()

/** A file name part: letters, digits and dashes. */
const slug = (text: string) =>
  text
    .trim()
    .replace(/[^0-9A-Za-z]+/g, "-")
    .replace(/^-|-$/g, "")
    .toLowerCase() || "codes"

const copy = (label: string, text: string) => {
  navigator.clipboard
    .writeText(text)
    .then(() => toast.success(`${label} copied`))
    .catch(() => toast.error(`Couldn't copy the ${label.toLowerCase()}.`))
}

const missingCell = <span className="text-muted-foreground">—</span>

function buildColumns(qrCode: boolean, sequentialNumber: boolean) {
  return columnHelper.columns([
    columnHelper.accessor("no", {
      header: "No.",
      cell: ({ getValue }) => formatCount(getValue()),
      meta: {
        className: "w-24 tabular-nums",
        cellClassName: "text-muted-foreground",
      },
    }),
    ...(sequentialNumber
      ? [
          columnHelper.accessor("number", {
            header: "Sequential number",
            cell: ({ getValue }) => getValue() ?? missingCell,
            meta: { cellClassName: "font-mono" },
          }),
        ]
      : []),
    ...(qrCode
      ? [
          columnHelper.accessor("qrCode", {
            header: "QR code",
            cell: ({ getValue }) => getValue() ?? missingCell,
            meta: { cellClassName: "font-mono" },
          }),
        ]
      : []),
    columnHelper.display({
      id: "actions",
      cell: ({ row }) => {
        const { no, number, qrCode: code } = row.original
        return (
          <RowActions label={`Actions for record ${no}`}>
            {code !== null && (
              <DropdownMenuItem onClick={() => copy("QR code", code)}>
                Copy QR code
              </DropdownMenuItem>
            )}
            {number !== null && (
              <DropdownMenuItem onClick={() => copy("Number", number)}>
                Copy number
              </DropdownMenuItem>
            )}
            <DropdownMenuItem
              onClick={() =>
                copy(
                  "Record",
                  [no, number, code].filter((part) => part !== null).join("\t")
                )
              }
            >
              Copy record
            </DropdownMenuItem>
          </RowActions>
        )
      },
      enableHiding: false,
      meta: { className: "w-8" },
    }),
  ])
}

interface CodeListProps {
  project: ProjectDto
  wristband: WristbandDto
  dataset: Dataset
}

/** Every record's number and QR code, a page at a time; CSV export. */
export function CodeList({ project, wristband, dataset }: CodeListProps) {
  const total = wristband.quantity
  const [pagination, setPagination] = useState<PaginationState>({
    pageIndex: 0,
    pageSize: 20,
  })
  // Keep the page in range when the quantity shrinks.
  const pageCount = Math.max(1, Math.ceil(total / pagination.pageSize))
  const page = {
    pageIndex: Math.min(pagination.pageIndex, pageCount - 1),
    pageSize: pagination.pageSize,
  }
  const records = useQuery(
    recordsPageQuery(wristband.id, page.pageIndex, page.pageSize)
  )
  const columns = useMemo(
    () => buildColumns(wristband.qrCode, wristband.sequentialNumber),
    [wristband.qrCode, wristband.sequentialNumber]
  )
  const table = useTable({
    features: dataTableFeatures,
    data: records.data?.rows ?? [],
    columns,
    getRowId: (row) => String(row.no),
    manualPagination: true,
    rowCount: total,
    state: { pagination: page },
    // Updates start from the clamped page, not a page past the end.
    onPaginationChange: (updater) =>
      setPagination(typeof updater === "function" ? updater(page) : updater),
  })

  const missing = wristband.qrCode && dataset.qrCount !== total
  const first = total === 0 ? 0 : page.pageIndex * page.pageSize + 1
  const last = Math.min(total, (page.pageIndex + 1) * page.pageSize)
  const exportCsv = () => {
    pickCsvSavePath(`${slug(project.name)}-${slug(wristband.name)}-codes.csv`)
      .then(async (path) => {
        if (!path) return
        await commands.exportCodesCsv(wristband.id, path)
        toast.success("Code list saved")
      })
      .catch((error: unknown) => toast.error(commandErrorMessage(error)))
  }

  return (
    <section className="@container/data-table flex flex-col gap-4">
      <DataTableToolbar>
        <div className="flex flex-col gap-1">
          <h2 className="font-heading text-lg font-medium">Code list</h2>
          <p className="text-sm text-muted-foreground tabular-nums">
            {formatCount(total)} {total === 1 ? "record" : "records"}
            {missing &&
              ` · ${formatCount(dataset.qrCount)} with a QR code. Generate or import all codes to export.`}
          </p>
        </div>
        <div className="flex items-center gap-2">
          <DataTableColumnsMenu table={table} />
          <Button
            variant="outline"
            size="sm"
            onClick={exportCsv}
            disabled={missing}
          >
            <IconFileExport data-icon="inline-start" />
            Export CSV
          </Button>
        </div>
      </DataTableToolbar>
      <DataTable
        table={table}
        emptyMessage={
          records.isError ? (
            commandErrorMessage(records.error)
          ) : records.isPending ? (
            <Spinner className="mx-auto" />
          ) : (
            "No records."
          )
        }
      />
      <DataTablePagination
        table={table}
        pageSizes={CODE_PAGE_SIZES}
        summary={`${formatCount(first)}–${formatCount(last)} of ${formatCount(total)} records`}
      />
    </section>
  )
}
