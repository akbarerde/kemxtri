import { useId } from "react"
import { FlexRender } from "@tanstack/react-table"
import type { ReactTable, RowData } from "@tanstack/react-table"
import {
  IconChevronLeft,
  IconChevronRight,
  IconChevronsLeft,
  IconChevronsRight,
} from "@tabler/icons-react"
import { Button } from "@kemxtri/ui/components/button"
import { Label } from "@kemxtri/ui/components/label"
import { Skeleton } from "@kemxtri/ui/components/skeleton"
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@kemxtri/ui/components/select"
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@kemxtri/ui/components/table"
import { cn } from "@kemxtri/ui/lib/utils"

import { PAGE_SIZES } from "./features"
import type { DataTableFeatures } from "./features"
import { useT } from "@/lib/i18n"

export type DataTableInstance<TData extends RowData> = ReactTable<
  DataTableFeatures,
  TData
>

interface DataTableProps<TData extends RowData> {
  table: DataTableInstance<TData>
  className?: string
  loadingRows?: number
  /** Shown in place of the rows when there are none. */
  emptyMessage: React.ReactNode
}

/**
 * Roomy cells: the columns share the table's width in proportion to their
 * content, with a gutter between them.
 */
const CELL = "px-4"

/** The bordered grid of a data table: sticky header, rows, empty row. */
export function DataTable<TData extends RowData>({
  table,
  emptyMessage,
  className,
  loadingRows = 0,
}: DataTableProps<TData>) {
  // Subscribes to the language, so headers and cells re-render with it.
  useT()
  const rows = table.getRowModel().rows

  return (
    <div className={cn("overflow-hidden rounded-lg border", className)}>
      <Table aria-busy={loadingRows > 0}>
        <TableHeader className="sticky top-0 z-10 bg-muted">
          {table.getHeaderGroups().map((headerGroup) => (
            <TableRow key={headerGroup.id}>
              {headerGroup.headers.map((header) => (
                <TableHead
                  key={header.id}
                  colSpan={header.colSpan}
                  aria-sort={
                    header.column.getIsSorted() === "asc"
                      ? "ascending"
                      : header.column.getIsSorted() === "desc"
                        ? "descending"
                        : undefined
                  }
                  className={cn(CELL, header.column.columnDef.meta?.className)}
                >
                  {header.isPlaceholder ? null : <FlexRender header={header} />}
                </TableHead>
              ))}
            </TableRow>
          ))}
        </TableHeader>
        <TableBody>
          {loadingRows > 0 ? (
            Array.from({ length: loadingRows }, (_, row) => (
              <TableRow key={row} aria-hidden>
                {table.getVisibleLeafColumns().map((column) => (
                  <TableCell key={column.id} className="h-12 px-4">
                    <Skeleton className="h-3 w-16 max-w-full" />
                  </TableCell>
                ))}
              </TableRow>
            ))
          ) : rows.length > 0 ? (
            rows.map((row) => (
              <TableRow
                key={row.id}
                data-state={row.getIsSelected() ? "selected" : undefined}
              >
                {row.getVisibleCells().map((cell) => (
                  <TableCell
                    key={cell.id}
                    className={cn(
                      CELL,
                      cell.column.columnDef.meta?.className,
                      cell.column.columnDef.meta?.cellClassName
                    )}
                  >
                    <FlexRender cell={cell} />
                  </TableCell>
                ))}
              </TableRow>
            ))
          ) : (
            <TableRow>
              <TableCell
                colSpan={table.getVisibleLeafColumns().length}
                className="h-24 text-center text-muted-foreground"
              >
                {emptyMessage}
              </TableCell>
            </TableRow>
          )}
        </TableBody>
      </Table>
    </div>
  )
}

interface DataTablePaginationProps<TData extends RowData> {
  table: DataTableInstance<TData>
  /** Left of the page controls. Defaults to the selected-rows count. */
  summary?: React.ReactNode
  pageSizes?: ReadonlyArray<number>
}

/** Selected count, rows per page, "Page X of Y" and the page buttons. */
export function DataTablePagination<TData extends RowData>({
  table,
  summary,
  pageSizes = PAGE_SIZES,
}: DataTablePaginationProps<TData>) {
  const id = useId()
  const t = useT()
  const { pageIndex, pageSize } = table.state.pagination
  const pageCount = Math.max(table.getPageCount(), 1)
  const selected = table.getSelectedRowModel().rows.length

  return (
    <div className="flex items-center justify-between">
      <div className="hidden flex-1 text-sm text-muted-foreground tabular-nums lg:flex">
        {summary ??
          t("table.selected", { selected, total: table.getRowCount() })}
      </div>
      <div className="flex w-full items-center gap-8 lg:w-fit">
        <div className="hidden items-center gap-2 lg:flex">
          <Label htmlFor={id} className="text-sm font-medium">
            {t("table.rowsPerPage")}
          </Label>
          <Select
            value={`${pageSize}`}
            onValueChange={(value) => table.setPageSize(Number(value))}
            items={pageSizes.map((size) => ({
              label: `${size}`,
              value: `${size}`,
            }))}
          >
            <SelectTrigger size="sm" className="w-20" id={id}>
              <SelectValue placeholder={pageSize} />
            </SelectTrigger>
            <SelectContent side="top">
              <SelectGroup>
                {pageSizes.map((size) => (
                  <SelectItem key={size} value={`${size}`}>
                    {size}
                  </SelectItem>
                ))}
              </SelectGroup>
            </SelectContent>
          </Select>
        </div>
        <div className="flex w-fit items-center justify-center text-sm font-medium tabular-nums">
          {t("table.page", { page: pageIndex + 1, pages: pageCount })}
        </div>
        <div className="ml-auto flex items-center gap-2 lg:ml-0">
          <Button
            variant="outline"
            className="hidden size-8 lg:flex"
            size="icon"
            onClick={() => table.setPageIndex(0)}
            disabled={!table.getCanPreviousPage()}
          >
            <span className="sr-only">{t("table.firstPage")}</span>
            <IconChevronsLeft />
          </Button>
          <Button
            variant="outline"
            className="size-8"
            size="icon"
            onClick={() => table.previousPage()}
            disabled={!table.getCanPreviousPage()}
          >
            <span className="sr-only">{t("table.previousPage")}</span>
            <IconChevronLeft />
          </Button>
          <Button
            variant="outline"
            className="size-8"
            size="icon"
            onClick={() => table.nextPage()}
            disabled={!table.getCanNextPage()}
          >
            <span className="sr-only">{t("table.nextPage")}</span>
            <IconChevronRight />
          </Button>
          <Button
            variant="outline"
            className="hidden size-8 lg:flex"
            size="icon"
            onClick={() => table.setPageIndex(pageCount - 1)}
            disabled={!table.getCanNextPage()}
          >
            <span className="sr-only">{t("table.lastPage")}</span>
            <IconChevronsRight />
          </Button>
        </div>
      </div>
    </div>
  )
}
