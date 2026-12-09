import {
  columnVisibilityFeature,
  createExpandedRowModel,
  createPaginatedRowModel,
  createSortedRowModel,
  rowPaginationFeature,
  rowExpandingFeature,
  rowSelectionFeature,
  rowSortingFeature,
  tableFeatures,
} from "@tanstack/react-table"
import type { CellData, RowData, TableFeatures } from "@tanstack/react-table"

/**
 * The features every KEMXTRI data table uses: hideable columns, pages and
 * row selection. Filtering happens before the data reaches the table.
 */
export const dataTableFeatures = tableFeatures({
  columnVisibilityFeature,
  rowExpandingFeature,
  rowPaginationFeature,
  rowSelectionFeature,
  rowSortingFeature,
  expandedRowModel: createExpandedRowModel(),
  paginatedRowModel: createPaginatedRowModel(),
  sortedRowModel: createSortedRowModel(),
})

export type DataTableFeatures = typeof dataTableFeatures

/** The "Rows per page" choices. */
export const PAGE_SIZES: ReadonlyArray<number> = [10, 20, 30, 40, 50]

declare module "@tanstack/react-table" {
  interface ColumnMeta<
    in out TFeatures extends TableFeatures,
    in out TData extends RowData,
    TValue extends CellData = CellData,
  > {
    /** The name in the Columns menu, when the header isn't plain text. */
    label?: string
    /** Classes for the column's header and cells, for example alignment. */
    className?: string
    /** Classes for the cells only, for example a monospaced font. */
    cellClassName?: string
  }
}
