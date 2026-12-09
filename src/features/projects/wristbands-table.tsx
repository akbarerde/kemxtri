import { useId, useMemo, useState } from "react"
import { Link } from "@tanstack/react-router"
import { createColumnHelper, useTable } from "@tanstack/react-table"
import type { Column, RowSelectionState } from "@tanstack/react-table"
import {
  IconArrowDown,
  IconArrowUp,
  IconArrowsSort,
  IconCircleCheck,
  IconCircleCheckFilled,
  IconLoader,
  IconPrinter,
  IconTag,
  IconTrash,
} from "@tabler/icons-react"
import { toast } from "sonner"
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@kemxtri/ui/components/alert-dialog"
import { Badge } from "@kemxtri/ui/components/badge"
import { Button } from "@kemxtri/ui/components/button"
import {
  DropdownMenuItem,
  DropdownMenuSeparator,
} from "@kemxtri/ui/components/dropdown-menu"
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@kemxtri/ui/components/empty"
import { Input } from "@kemxtri/ui/components/input"
import { Spinner } from "@kemxtri/ui/components/spinner"

import { useDeleteWristbands } from "./queries"
import {
  STATUS_LABEL_KEYS,
  STATUS_TABS,
  TAB_LABEL_KEYS,
  countByStatus,
  filterByStatus,
} from "./status"
import type { StatusTab } from "./status"
import { WristbandDialog } from "./wristband-dialog"
import {
  BatchGenerateDialog,
  canGenerate,
} from "@/features/generate/batch-generate-dialog"
import { GenerateDialog } from "@/features/generate/generate-dialog"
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
import type { WristbandDto, WristbandStatusDto } from "@/lib/ipc/bindings"
import { translate, useT } from "@/lib/i18n"
import type { T } from "@/lib/i18n"
import { commandErrorMessage } from "@/lib/ipc/errors"

const columnHelper = createColumnHelper<DataTableFeatures, WristbandDto>()

const STATUS_ICONS: Record<WristbandStatusDto, React.ReactNode> = {
  in_progress: <IconLoader />,
  ready_to_export: <IconCircleCheck />,
  exported: <IconCircleCheckFilled className="fill-chart-1" />,
}

interface RowHandlers {
  onEdit: (row: WristbandDto) => void
  onDelete: (rows: Array<WristbandDto>) => void
  onGenerate?: (rows: Array<WristbandDto>) => void
}

/** A header button that cycles this column's sort direction. */
function SortableHeader<TValue>({
  column,
  label,
}: {
  column: Column<DataTableFeatures, WristbandDto, TValue>
  label: string
}) {
  const t = useT()
  const sorted = column.getIsSorted()
  return (
    <Button
      variant="ghost"
      size="sm"
      className="-ml-2 h-7 gap-1 px-2 text-xs font-medium text-muted-foreground hover:text-foreground"
      onClick={() => column.toggleSorting(sorted === "asc")}
      aria-label={`${t("common.sortBy")}: ${label}`}
    >
      {label}
      {sorted === "asc" ? (
        <IconArrowUp />
      ) : sorted === "desc" ? (
        <IconArrowDown />
      ) : (
        <IconArrowsSort />
      )}
    </Button>
  )
}

function buildColumns(
  showProject: boolean,
  { onEdit, onDelete, onGenerate }: RowHandlers,
  t: T
) {
  return columnHelper.columns([
    selectColumn<WristbandDto>(),
    ...(showProject
      ? [
          columnHelper.accessor("projectName", {
            header: ({ column }) => (
              <SortableHeader column={column} label={t("wristband.project")} />
            ),
            meta: { label: t("wristband.project") },
            cell: ({ row }) => (
              <Link
                to="/projects/$projectId"
                params={{ projectId: row.original.projectId }}
                className="underline underline-offset-4"
              >
                {row.original.projectName}
              </Link>
            ),
          }),
        ]
      : []),
    columnHelper.accessor("name", {
      header: ({ column }) => (
        <SortableHeader column={column} label={t("wristband.wristband")} />
      ),
      meta: { label: t("wristband.wristband") },
      cell: ({ row }) => (
        <Link
          to="/projects/$projectId/wristbands/$wristbandId"
          params={{
            projectId: row.original.projectId,
            wristbandId: row.original.id,
          }}
          className="font-medium underline underline-offset-4"
        >
          {row.original.name}
        </Link>
      ),
      enableHiding: false,
    }),
    columnHelper.accessor("category", {
      header: ({ column }) => (
        <SortableHeader column={column} label={t("wristband.category")} />
      ),
      meta: { label: t("wristband.category") },
      cell: ({ getValue }) => (
        <Badge variant="outline" className="px-1.5 text-muted-foreground">
          {getValue()}
        </Badge>
      ),
    }),
    columnHelper.accessor("material", {
      header: ({ column }) => (
        <SortableHeader column={column} label={t("wristband.material")} />
      ),
      meta: { label: t("wristband.material") },
      cell: ({ getValue }) =>
        getValue() || <span className="text-muted-foreground">—</span>,
    }),
    columnHelper.accessor("quantity", {
      header: ({ column }) => (
        <SortableHeader column={column} label={t("wristband.quantity")} />
      ),
      cell: ({ getValue }) => t.count(getValue()),
      meta: { label: t("wristband.quantity"), className: "tabular-nums" },
    }),
    columnHelper.accessor("status", {
      header: t("common.status"),
      cell: ({ getValue }) => (
        <Badge variant="outline" className="px-1.5 text-muted-foreground">
          {STATUS_ICONS[getValue()]}
          {t(STATUS_LABEL_KEYS[getValue()])}
        </Badge>
      ),
    }),
    columnHelper.accessor("updatedAtMs", {
      header: ({ column }) => (
        <SortableHeader column={column} label={t("common.updated")} />
      ),
      cell: ({ getValue }) => t.date(getValue()),
      meta: { label: t("common.updated"), className: "tabular-nums" },
    }),
    columnHelper.display({
      id: "actions",
      cell: ({ row }) => {
        const params = {
          projectId: row.original.projectId,
          wristbandId: row.original.id,
        }
        return (
          <RowActions
            label={t("common.actionsFor", { name: row.original.name })}
          >
            <DropdownMenuItem
              render={
                <Link
                  to="/projects/$projectId/wristbands/$wristbandId/artwork"
                  params={params}
                />
              }
            >
              {t("wristband.tab.artwork")}
            </DropdownMenuItem>
            <DropdownMenuItem
              render={
                <Link
                  to="/projects/$projectId/wristbands/$wristbandId/data"
                  params={params}
                />
              }
            >
              {t("wristband.tab.data")}
            </DropdownMenuItem>
            <DropdownMenuItem onClick={() => onEdit(row.original)}>
              {t("common.editEllipsis")}
            </DropdownMenuItem>
            {onGenerate && (
              <DropdownMenuItem
                disabled={!canGenerate(row.original)}
                onClick={() => onGenerate([row.original])}
              >
                {t("canvas.generateEllipsis")}
                {!canGenerate(row.original) && (
                  <span className="text-muted-foreground">
                    — {t("wristband.generateBlockedHint")}
                  </span>
                )}
              </DropdownMenuItem>
            )}
            <DropdownMenuSeparator />
            <DropdownMenuItem
              variant="destructive"
              onClick={() => onDelete([row.original])}
            >
              {t("common.delete")}
            </DropdownMenuItem>
          </RowActions>
        )
      },
      enableHiding: false,
      meta: { className: "w-px" },
    }),
  ])
}

interface WristbandsTableProps {
  rows: Array<WristbandDto>
  /** Adds a Project column, for lists that span projects. */
  showProject: boolean
  showGenerate?: boolean
  /** Tab selected first; defaults to "all". */
  defaultStatus?: StatusTab
  /** Notified when the status tab changes (for headings above the table). */
  onTabChange?: (tab: StatusTab) => void
  /** A toolbar button, for example "Add wristband". */
  action?: React.ReactNode
  /** Shown in the empty state, for example an "Add wristband" button. */
  emptyAction?: React.ReactNode
}

/** Wristbands with status views, row actions, selection and pages. */
export function WristbandsTable({
  rows,
  showProject,
  showGenerate = false,
  defaultStatus = "all",
  onTabChange,
  action,
  emptyAction,
}: WristbandsTableProps) {
  const [tab, setTab] = useState<StatusTab>(defaultStatus)
  const [query, setQuery] = useState("")
  const [rowSelection, setRowSelection] = useState<RowSelectionState>({})
  const hintId = useId()
  const [toDelete, setToDelete] = useState<Array<WristbandDto> | null>(null)
  const [editing, setEditing] = useState<WristbandDto | null>(null)
  const [generating, setGenerating] = useState<Array<WristbandDto>>([])
  const t = useT()
  const counts = countByStatus(rows)
  const visible = useMemo(() => filterByStatus(rows, tab), [rows, tab])
  const needle = query.trim().toLowerCase()
  const searched = needle
    ? visible.filter((wristband) =>
        [
          wristband.name,
          wristband.projectName,
          wristband.category,
          wristband.material,
        ].some((value) => value.toLowerCase().includes(needle))
      )
    : visible
  const columns = useMemo(
    () =>
      buildColumns(
        showProject,
        {
          onEdit: setEditing,
          onDelete: setToDelete,
          onGenerate: showGenerate ? setGenerating : undefined,
        },
        t
      ),
    [showProject, showGenerate, t]
  )
  const readyVisible = searched.filter(
    (wristband) => wristband.status === "ready_to_export"
  )
  const allReadySelected =
    readyVisible.length > 0 &&
    readyVisible.every((wristband) => wristband.id in rowSelection)
  const toggleSelectAllReady = () => {
    setRowSelection(
      allReadySelected
        ? {}
        : Object.fromEntries(
            readyVisible.map((wristband) => [wristband.id, true])
          )
    )
  }

  const table = useTable({
    features: dataTableFeatures,
    data: searched,
    columns,
    getRowId: (row) => row.id,
    enableRowSelection: true,
    state: { rowSelection },
    onRowSelectionChange: setRowSelection,
    initialState: {
      pagination: { pageIndex: 0, pageSize: 10 },
      // The dashboard work block starts in a status view, without the
      // often-empty Material column; it can be re-shown from Columns.
      ...(defaultStatus !== "all"
        ? { columnVisibility: { material: false } }
        : {}),
    },
  })
  const selected = table.getSelectedRowModel().rows.map((row) => row.original)

  if (rows.length === 0) {
    return (
      <Empty className="border">
        <EmptyHeader>
          <EmptyMedia variant="icon">
            <IconTag />
          </EmptyMedia>
          <EmptyTitle>{t("wristband.emptyTitle")}</EmptyTitle>
          <EmptyDescription>{t("wristband.emptyDescription")}</EmptyDescription>
        </EmptyHeader>
        {emptyAction && <EmptyContent>{emptyAction}</EmptyContent>}
      </Empty>
    )
  }

  const generatable = selected.filter(canGenerate).length
  const hintText =
    selected.length === 0
      ? null
      : generatable === 0
        ? t("wristband.generateBlockedHint")
        : generatable < selected.length
          ? t("wristband.generatePartialHint")
          : null

  return (
    <div className="@container/data-table flex flex-col gap-2">
      <DataTableToolbar>
        <DataTableViews
          showZeroCounts
          value={tab}
          onValueChange={(next) => {
            setTab(next)
            onTabChange?.(next)
            table.resetRowSelection()
            table.setPageIndex(0)
          }}
          views={STATUS_TABS.map((value) => ({
            value,
            label: t(TAB_LABEL_KEYS[value]),
            count: counts[value],
          }))}
        />
        <Input
          value={query}
          onChange={(event) => {
            setQuery(event.target.value)
            table.resetRowSelection()
            table.setPageIndex(0)
          }}
          placeholder={t("wristband.searchPlaceholder")}
          aria-label={t("wristband.searchPlaceholder")}
          className="w-56"
        />
        <div className="flex items-center gap-2">
          {tab === "ready_to_export" && readyVisible.length > 0 && (
            <Button variant="outline" size="sm" onClick={toggleSelectAllReady}>
              {t("wristband.selectAllReady", {
                count: t.count(readyVisible.length),
              })}
            </Button>
          )}
          {showGenerate && (
            <Button
              size="sm"
              disabled={generatable === 0}
              aria-describedby={hintText ? hintId : undefined}
              onClick={() => setGenerating(selected)}
            >
              <IconPrinter data-icon="inline-start" />
              {t("generate.generateCount", { count: generatable })}
            </Button>
          )}
          {selected.length > 0 && (
            <Button
              variant="outline"
              size="sm"
              className="text-destructive"
              onClick={() => setToDelete(selected)}
            >
              <IconTrash data-icon="inline-start" />
              {t("common.deleteCount", { count: selected.length })}
            </Button>
          )}
          <DataTableColumnsMenu table={table} />
          {action}
        </div>
      </DataTableToolbar>
      {hintText && (
        <p id={hintId} className="text-sm text-muted-foreground">
          {hintText}
        </p>
      )}
      <DataTable
        table={table}
        emptyMessage={
          needle ? (
            <span className="inline-flex items-center gap-2">
              {t("wristband.noSearchMatch")}
              <Button
                variant="link"
                size="sm"
                className="h-auto p-0"
                onClick={() => {
                  setQuery("")
                  table.setPageIndex(0)
                }}
              >
                {t("wristband.clearSearch")}
              </Button>
            </span>
          ) : (
            t("wristband.noStatusMatch")
          )
        }
      />
      <DataTablePagination table={table} />
      {editing && (
        <WristbandDialog
          projectId={editing.projectId}
          wristband={editing}
          open
          onOpenChange={(open) => {
            if (!open) setEditing(null)
          }}
        />
      )}
      {showGenerate && (
        <>
          <GenerateDialog
            wristbandId={generating[0]?.id ?? ""}
            open={generating.length === 1}
            onOpenChange={(open) => {
              if (!open) setGenerating([])
            }}
          />
          <BatchGenerateDialog
            wristbands={generating}
            open={generating.length > 1}
            onOpenChange={(open) => {
              if (open) return
              setGenerating([])
              table.resetRowSelection()
            }}
          />
        </>
      )}
      <DeleteWristbandsDialog
        wristbands={toDelete}
        onDone={(deleted) => {
          setToDelete(null)
          if (deleted) table.resetRowSelection()
        }}
      />
    </div>
  )
}

interface DeleteWristbandsDialogProps {
  wristbands: Array<WristbandDto> | null
  onDone: (deleted: boolean) => void
}

function DeleteWristbandsDialog({
  wristbands,
  onDone,
}: DeleteWristbandsDialogProps) {
  const remove = useDeleteWristbands()
  const t = useT()
  const list = wristbands ?? []
  const single = list.length === 1 ? list[0] : null
  const question = single
    ? t("common.deleteNamed", { name: single.name })
    : t("wristband.deleteManyQuestion", { count: list.length })

  return (
    <AlertDialog
      open={wristbands !== null}
      onOpenChange={(open) => {
        if (!open && !remove.isPending) onDone(false)
      }}
    >
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>
            {single ? t("wristband.deleteOne") : t("wristband.deleteMany")}
          </AlertDialogTitle>
          <AlertDialogDescription>
            {question}
            {list.length > 1 && (
              <span className="mt-1 block">
                {list
                  .slice(0, 5)
                  .map((wristband) => wristband.name)
                  .join(", ")}
                {list.length > 5 &&
                  ` — ${t("wristband.deleteMore", { count: t.count(list.length - 5) })}`}
              </span>
            )}
            {remove.error && (
              <span className="mt-2 block text-destructive">
                {commandErrorMessage(remove.error)}
              </span>
            )}
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel disabled={remove.isPending}>
            {t("common.cancel")}
          </AlertDialogCancel>
          <AlertDialogAction
            variant="destructive"
            disabled={remove.isPending}
            onClick={() =>
              remove.mutate(
                list.map((wristband) => wristband.id),
                {
                  onSuccess: () => {
                    toast.success(
                      single
                        ? translate("wristband.deletedOne", {
                            name: single.name,
                          })
                        : translate("wristband.deletedMany", {
                            count: list.length,
                          })
                    )
                    onDone(true)
                  },
                }
              )
            }
          >
            {remove.isPending && <Spinner data-icon="inline-start" />}
            {t("common.delete")}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}
