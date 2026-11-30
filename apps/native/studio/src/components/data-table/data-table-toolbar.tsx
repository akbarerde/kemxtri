import { useId } from "react"
import { createColumnHelper } from "@tanstack/react-table"
import type { RowData } from "@tanstack/react-table"
import {
  IconChevronDown,
  IconDotsVertical,
  IconLayoutColumns,
} from "@tabler/icons-react"
import { Badge } from "@workspace/ui/components/badge"
import { Button } from "@workspace/ui/components/button"
import { Checkbox } from "@workspace/ui/components/checkbox"
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuTrigger,
} from "@workspace/ui/components/dropdown-menu"
import { Label } from "@workspace/ui/components/label"
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@workspace/ui/components/select"
import { Tabs, TabsList, TabsTrigger } from "@workspace/ui/components/tabs"

import type { DataTableInstance } from "./data-table"
import type { DataTableFeatures } from "./features"
import { translate, useT } from "@/lib/i18n"

/** The row above a table: views on the left, actions on the right. */
export function DataTableToolbar({ children }: { children: React.ReactNode }) {
  return (
    <div className="flex min-h-8 flex-wrap items-center justify-between gap-2">
      {children}
    </div>
  )
}

export interface DataTableView<TValue extends string> {
  value: TValue
  label: string
  count?: number
}

interface DataTableViewsProps<TValue extends string> {
  views: ReadonlyArray<DataTableView<TValue>>
  value: TValue
  onValueChange: (value: TValue) => void
  showZeroCounts?: boolean
}

/**
 * Tabs with count badges; a select where the table is narrow. Place inside
 * an `@container/data-table` element.
 */
export function DataTableViews<TValue extends string>({
  views,
  value,
  onValueChange,
  showZeroCounts = false,
}: DataTableViewsProps<TValue>) {
  const id = useId()
  const t = useT()
  const choose = (next: unknown) => {
    const view = views.find((item) => item.value === next)
    if (view) onValueChange(view.value)
  }

  return (
    <>
      <Label htmlFor={id} className="sr-only">
        {t("table.view")}
      </Label>
      <Select
        value={value}
        onValueChange={choose}
        items={views.map((view) => ({ label: view.label, value: view.value }))}
      >
        <SelectTrigger
          className="flex w-fit @3xl/data-table:hidden"
          size="sm"
          id={id}
        >
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectGroup>
            {views.map((view) => (
              <SelectItem key={view.value} value={view.value}>
                {view.label}
                {view.count !== undefined && ` (${t.count(view.count)})`}
              </SelectItem>
            ))}
          </SelectGroup>
        </SelectContent>
      </Select>
      <Tabs value={value} onValueChange={choose}>
        <TabsList className="hidden **:data-[slot=badge]:size-5 **:data-[slot=badge]:rounded-full **:data-[slot=badge]:bg-muted-foreground/30 **:data-[slot=badge]:px-1 @3xl/data-table:flex">
          {views.map((view) => (
            <TabsTrigger key={view.value} value={view.value}>
              {view.label}
              {view.count !== undefined &&
                (showZeroCounts || view.count > 0) && (
                  <Badge variant="secondary" className="w-auto! min-w-5">
                    {t.count(view.count)}
                  </Badge>
                )}
            </TabsTrigger>
          ))}
        </TabsList>
      </Tabs>
    </>
  )
}

/** The "Customize Columns" menu: shows or hides the hideable columns. */
export function DataTableColumnsMenu<TData extends RowData>({
  table,
}: {
  table: DataTableInstance<TData>
}) {
  const t = useT()
  const columns = table
    .getAllLeafColumns()
    .filter((column) => column.getCanHide())

  return (
    <DropdownMenu>
      <DropdownMenuTrigger render={<Button variant="outline" size="sm" />}>
        <IconLayoutColumns data-icon="inline-start" />
        <span className="hidden lg:inline">{t("table.customizeColumns")}</span>
        <span className="lg:hidden">{t("table.columns")}</span>
        <IconChevronDown data-icon="inline-end" />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="w-44">
        {columns.map((column) => {
          const { header, meta } = column.columnDef
          return (
            <DropdownMenuCheckboxItem
              key={column.id}
              checked={column.getIsVisible()}
              onCheckedChange={(visible) => column.toggleVisibility(visible)}
            >
              {meta?.label ?? (typeof header === "string" ? header : column.id)}
            </DropdownMenuCheckboxItem>
          )
        })}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

/** The checkbox column: select a row, or every row on the page. */
export function selectColumn<TData extends RowData>() {
  return createColumnHelper<DataTableFeatures, TData>().display({
    id: "select",
    header: ({ table }) => (
      <div className="flex items-center justify-center">
        <Checkbox
          checked={table.getIsAllPageRowsSelected()}
          indeterminate={
            table.getIsSomePageRowsSelected() &&
            !table.getIsAllPageRowsSelected()
          }
          onCheckedChange={(checked) =>
            table.toggleAllPageRowsSelected(checked)
          }
          aria-label={translate("table.selectAll")}
        />
      </div>
    ),
    cell: ({ row }) => (
      <div className="flex items-center justify-center">
        <Checkbox
          checked={row.getIsSelected()}
          disabled={!row.getCanSelect()}
          onCheckedChange={(checked) => row.toggleSelected(checked)}
          aria-label={translate("table.selectRow")}
        />
      </div>
    ),
    enableHiding: false,
    meta: { className: "w-px pr-0" },
  })
}

interface RowActionsProps {
  /** For screen readers, for example "Actions for VVIP". */
  label: string
  children: React.ReactNode
}

/** The ⋮ button at the end of a row and its menu. */
export function RowActions({ label, children }: RowActionsProps) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        render={
          <Button
            variant="ghost"
            className="ml-auto flex size-8 text-muted-foreground data-open:bg-muted"
            size="icon"
          />
        }
      >
        <IconDotsVertical />
        <span className="sr-only">{label}</span>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="w-40">
        {children}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
