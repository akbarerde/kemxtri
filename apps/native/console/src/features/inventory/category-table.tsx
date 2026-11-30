import { useMemo, useState } from "react"
import { createColumnHelper, useTable } from "@tanstack/react-table"
import type { ExpandedState } from "@tanstack/react-table"
import {
  IconChevronDown,
  IconChevronRight,
  IconCornerDownRight,
  IconPlus,
  IconSearch,
  IconTrash,
} from "@tabler/icons-react"
import { toast } from "sonner"
import {
  AlertDialog,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@workspace/ui/components/alert-dialog"
import { Button } from "@workspace/ui/components/button"
import {
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuSeparator,
} from "@workspace/ui/components/dropdown-menu"
import {
  InputGroup,
  InputGroupAddon,
  InputGroupInput,
} from "@workspace/ui/components/input-group"
import { Spinner } from "@workspace/ui/components/spinner"

import { CategoryDialog } from "./category-dialog"
import { MATERIAL_CATEGORY, useDeleteCategories } from "./queries"
import {
  DataTable,
  DataTablePagination,
} from "@/components/data-table/data-table"
import {
  DataTableColumnsMenu,
  DataTableToolbar,
  RowActions,
  selectColumn,
} from "@/components/data-table/data-table-toolbar"
import { dataTableFeatures } from "@/components/data-table/features"
import type { DataTableFeatures } from "@/components/data-table/features"
import { useT } from "@/lib/i18n"
import type { CategoryDto } from "@workspace/api-client"
import { commandErrorMessage } from "@/lib/ipc/errors"

type CategoryRow = CategoryDto & { children?: Array<CategoryRow> }

const column = createColumnHelper<DataTableFeatures, CategoryRow>()

export function CategoryTable({
  categories,
}: {
  categories: Array<CategoryDto>
}) {
  const t = useT()
  const [filter, setFilter] = useState("")
  const [expanded, setExpanded] = useState<ExpandedState>(true)
  const [editing, setEditing] = useState<CategoryDto | null>()
  const [parent, setParent] = useState<string | null>(null)
  const [deleting, setDeleting] = useState<Array<CategoryDto>>([])
  const remove = useDeleteCategories()
  const query = filter.trim().toLowerCase()
  const rows = useMemo(() => {
    const roots = new Map<string, CategoryRow>()
    for (const category of categories) {
      if (!category.parent)
        roots.set(category.name, { ...category, children: [] })
    }
    for (const category of categories) {
      if (category.parent) roots.get(category.parent)?.children?.push(category)
    }
    const matches = (category: CategoryDto) =>
      category.name.toLowerCase().includes(query) ||
      category.description.toLowerCase().includes(query)
    return [...roots.values()].flatMap((root) => {
      if (matches(root)) return [root]
      const children = root.children?.filter(matches)
      return children?.length ? [{ ...root, children }] : []
    })
  }, [categories, query])
  const columns = useMemo(
    () =>
      column.columns([
        selectColumn<CategoryRow>(),
        column.accessor("name", {
          header: t("common.name"),
          enableHiding: false,
          cell: ({ getValue, row }) => {
            const name = getValue()
            const open = row.getIsExpanded()
            const Chevron = open ? IconChevronDown : IconChevronRight
            return (
              <div className="flex items-center gap-1.5">
                {row.depth > 0 ? (
                  <div className="ml-6 flex size-6 shrink-0 items-center justify-center text-muted-foreground">
                    <IconCornerDownRight aria-hidden className="size-4" />
                  </div>
                ) : row.getCanExpand() ? (
                  <Button
                    variant="ghost"
                    size="icon-xs"
                    aria-expanded={open}
                    aria-label={t(
                      open
                        ? "inventory.collapseCategory"
                        : "inventory.expandCategory",
                      { name }
                    )}
                    disabled={!!query}
                    onClick={() => row.toggleExpanded()}
                  >
                    <Chevron aria-hidden />
                  </Button>
                ) : (
                  <span className="size-6 shrink-0" aria-hidden />
                )}
                <span className={row.depth ? undefined : "font-medium"}>
                  {name}
                </span>
              </div>
            )
          },
        }),
        column.accessor("parent", {
          header: t("inventory.parentCategory"),
          cell: ({ getValue }) => getValue() || "—",
        }),
        column.accessor("description", {
          header: t("common.description"),
          cell: ({ getValue }) => getValue() || "—",
          meta: {
            cellClassName:
              "min-w-32 max-w-lg wrap-anywhere whitespace-normal text-muted-foreground",
          },
        }),
        column.display({
          id: "actions",
          enableHiding: false,
          meta: { className: "w-px" },
          cell: ({ row }) => (
            <RowActions
              label={t("common.actionsFor", { name: row.original.name })}
            >
              <DropdownMenuGroup>
                <DropdownMenuItem
                  onClick={() => {
                    setParent(row.original.parent ?? null)
                    setEditing(row.original)
                  }}
                >
                  {t("common.editEllipsis")}
                </DropdownMenuItem>
                {!row.original.parent && (
                  <DropdownMenuItem
                    onClick={() => {
                      setParent(row.original.name)
                      setEditing(null)
                    }}
                  >
                    {t("inventory.addSubcategory")}
                  </DropdownMenuItem>
                )}
                <DropdownMenuSeparator />
                <DropdownMenuItem
                  variant="destructive"
                  disabled={row.original.name === MATERIAL_CATEGORY}
                  onClick={() => setDeleting([row.original])}
                >
                  {t("common.delete")}
                </DropdownMenuItem>
              </DropdownMenuGroup>
            </RowActions>
          ),
        }),
      ]),
    [t, query]
  )
  const table = useTable({
    features: dataTableFeatures,
    data: rows,
    columns,
    getRowId: (row) => row.name,
    getSubRows: (row) => row.children,
    paginateExpandedRows: false,
    autoResetExpanded: false,
    state: { expanded: query ? true : expanded },
    onExpandedChange: setExpanded,
    enableRowSelection: (row) => row.original.name !== MATERIAL_CATEGORY,
    enableSubRowSelection: false,
    initialState: {
      columnVisibility: { parent: false },
      pagination: { pageIndex: 0, pageSize: 10 },
    },
  })
  const selected = table
    .getSelectedRowModel()
    .flatRows.map((row) => row.original)
  const single = deleting.length === 1 ? deleting[0] : undefined

  return (
    <div className="@container/data-table flex flex-col gap-4">
      <DataTableToolbar>
        <div className="ml-auto flex flex-wrap items-center gap-2">
          <InputGroup className="h-8 w-56 max-w-full">
            <InputGroupAddon>
              <IconSearch />
            </InputGroupAddon>
            <InputGroupInput
              aria-label={t("inventory.filterCategories")}
              placeholder={t("inventory.filterCategories")}
              value={filter}
              onChange={(event) => {
                setFilter(event.target.value)
                table.setPageIndex(0)
                table.resetRowSelection()
              }}
            />
          </InputGroup>
          {selected.length > 0 && (
            <Button
              variant="outline"
              size="sm"
              className="text-destructive"
              onClick={() => setDeleting(selected)}
            >
              <IconTrash data-icon="inline-start" />
              {t("common.deleteCount", { count: selected.length })}
            </Button>
          )}
          <DataTableColumnsMenu table={table} />
          <Button
            size="sm"
            onClick={() => {
              setParent(null)
              setEditing(null)
            }}
          >
            <IconPlus data-icon="inline-start" />
            {t("inventory.addCategory")}
          </Button>
        </div>
      </DataTableToolbar>
      <DataTable table={table} emptyMessage={t("inventory.noCategoryMatch")} />
      <DataTablePagination
        table={table}
        summary={t("table.selected", {
          selected: selected.length,
          total: rows.reduce(
            (total, row) => total + 1 + (row.children?.length ?? 0),
            0
          ),
        })}
      />
      <CategoryDialog
        category={editing ?? null}
        parent={parent}
        parentCategories={categories
          .filter((category) => !category.parent)
          .map((category) => category.name)}
        open={editing !== undefined}
        onClose={() => setEditing(undefined)}
      />
      <AlertDialog
        open={deleting.length > 0}
        onOpenChange={(open) => {
          if (!open && !remove.isPending) {
            setDeleting([])
            remove.reset()
          }
        }}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>
              {t(
                single
                  ? "inventory.deleteCategory"
                  : "inventory.deleteCategories"
              )}
            </AlertDialogTitle>
            <AlertDialogDescription>
              {single
                ? t("common.deleteNamed", { name: single.name })
                : t("inventory.deleteCategoriesQuestion", {
                    count: deleting.length,
                  })}
            </AlertDialogDescription>
          </AlertDialogHeader>
          {remove.error && (
            <p role="alert" className="text-sm text-destructive">
              {commandErrorMessage(remove.error)}
            </p>
          )}
          <AlertDialogFooter>
            <AlertDialogCancel disabled={remove.isPending}>
              {t("common.cancel")}
            </AlertDialogCancel>
            <Button
              variant="destructive"
              disabled={remove.isPending || deleting.length === 0}
              onClick={() =>
                remove.mutate(
                  [...deleting]
                    .sort((a, b) => Number(!!b.parent) - Number(!!a.parent))
                    .map((category) => category.name),
                  {
                    onSuccess: () => {
                      setDeleting([])
                      table.resetRowSelection()
                      table.setPageIndex(0)
                      toast.success(t("inventory.categoriesDeleted"))
                    },
                  }
                )
              }
            >
              {remove.isPending && <Spinner data-icon="inline-start" />}
              {t("common.delete")}
            </Button>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  )
}
