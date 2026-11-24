import { useMemo, useState } from "react"
import { Link } from "@tanstack/react-router"
import { createColumnHelper, useTable } from "@tanstack/react-table"
import {
  IconCircleCheck,
  IconCircleCheckFilled,
  IconLoader,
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
} from "@workspace/ui/components/alert-dialog"
import { Badge } from "@workspace/ui/components/badge"
import { Button } from "@workspace/ui/components/button"
import {
  DropdownMenuItem,
  DropdownMenuSeparator,
} from "@workspace/ui/components/dropdown-menu"
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@workspace/ui/components/empty"
import { Spinner } from "@workspace/ui/components/spinner"

import { formatQuantity } from "./quantity"
import { useDeleteWristbands } from "./queries"
import {
  STATUS_LABELS,
  STATUS_TABS,
  TAB_LABELS,
  countByStatus,
  filterByStatus,
} from "./status"
import type { StatusTab } from "./status"
import { WristbandDialog } from "./wristband-dialog"
import { WristbandQuickView } from "./wristband-quick-view"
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
import { formatDate } from "@/lib/format"
import { commandErrorMessage } from "@/lib/ipc/errors"

const columnHelper = createColumnHelper<DataTableFeatures, WristbandDto>()

const STATUS_ICONS: Record<WristbandStatusDto, React.ReactNode> = {
  in_progress: <IconLoader />,
  ready_to_export: <IconCircleCheck />,
  exported: (
    <IconCircleCheckFilled className="fill-green-500 dark:fill-green-400" />
  ),
}

interface RowHandlers {
  onEdit: (row: WristbandDto) => void
  onDelete: (rows: Array<WristbandDto>) => void
}

function buildColumns(showProject: boolean, { onEdit, onDelete }: RowHandlers) {
  return columnHelper.columns([
    selectColumn<WristbandDto>(),
    columnHelper.accessor("name", {
      header: "Wristband",
      cell: ({ row }) => <WristbandQuickView row={row.original} />,
      enableHiding: false,
    }),
    ...(showProject
      ? [
          columnHelper.accessor("projectName", {
            header: "Project",
            cell: ({ row }) => (
              <Link
                to="/projects/$projectId"
                params={{ projectId: row.original.projectId }}
                className="underline-offset-4 hover:underline"
              >
                {row.original.projectName}
              </Link>
            ),
          }),
        ]
      : []),
    columnHelper.accessor("category", {
      header: "Category",
      cell: ({ getValue }) => (
        <Badge variant="outline" className="px-1.5 text-muted-foreground">
          {getValue()}
        </Badge>
      ),
    }),
    columnHelper.accessor("material", {
      header: "Material",
      cell: ({ getValue }) =>
        getValue() || <span className="text-muted-foreground">—</span>,
    }),
    columnHelper.accessor("quantity", {
      header: "Qty",
      cell: ({ getValue }) => formatQuantity(getValue()),
      meta: { className: "text-right tabular-nums" },
    }),
    columnHelper.accessor("securityCut", {
      header: "Security cut",
      cell: ({ getValue }) => (getValue() === "left" ? "Left" : "Right"),
    }),
    columnHelper.accessor("status", {
      header: "Status",
      cell: ({ getValue }) => (
        <Badge variant="outline" className="px-1.5 text-muted-foreground">
          {STATUS_ICONS[getValue()]}
          {STATUS_LABELS[getValue()]}
        </Badge>
      ),
    }),
    columnHelper.accessor("updatedAtMs", {
      header: "Updated",
      cell: ({ getValue }) => formatDate(getValue()),
      meta: { className: "tabular-nums" },
    }),
    columnHelper.display({
      id: "actions",
      cell: ({ row }) => {
        const params = {
          projectId: row.original.projectId,
          wristbandId: row.original.id,
        }
        return (
          <RowActions label={`Actions for ${row.original.name}`}>
            <DropdownMenuItem
              render={
                <Link
                  to="/projects/$projectId/wristbands/$wristbandId/artwork"
                  params={params}
                />
              }
            >
              Artwork
            </DropdownMenuItem>
            <DropdownMenuItem
              render={
                <Link
                  to="/projects/$projectId/wristbands/$wristbandId/data"
                  params={params}
                />
              }
            >
              Data
            </DropdownMenuItem>
            <DropdownMenuItem onClick={() => onEdit(row.original)}>
              Edit…
            </DropdownMenuItem>
            <DropdownMenuSeparator />
            <DropdownMenuItem
              variant="destructive"
              onClick={() => onDelete([row.original])}
            >
              Delete
            </DropdownMenuItem>
          </RowActions>
        )
      },
      enableHiding: false,
      meta: { className: "w-8" },
    }),
  ])
}

interface WristbandsTableProps {
  rows: Array<WristbandDto>
  /** Adds a Project column, for lists that span projects. */
  showProject: boolean
  /** A toolbar button, for example "Add wristband". */
  action?: React.ReactNode
  /** Shown in the empty state, for example an "Add wristband" button. */
  emptyAction?: React.ReactNode
}

/** Wristbands with status views, row actions, selection and pages. */
export function WristbandsTable({
  rows,
  showProject,
  action,
  emptyAction,
}: WristbandsTableProps) {
  const [tab, setTab] = useState<StatusTab>("all")
  const [toDelete, setToDelete] = useState<Array<WristbandDto> | null>(null)
  const [editing, setEditing] = useState<WristbandDto | null>(null)
  const counts = countByStatus(rows)
  const visible = useMemo(() => filterByStatus(rows, tab), [rows, tab])
  const columns = useMemo(
    () =>
      buildColumns(showProject, {
        onEdit: setEditing,
        onDelete: setToDelete,
      }),
    [showProject]
  )
  const table = useTable({
    features: dataTableFeatures,
    data: visible,
    columns,
    getRowId: (row) => row.id,
    enableRowSelection: true,
    initialState: { pagination: { pageIndex: 0, pageSize: 10 } },
  })
  const selected = table.getSelectedRowModel().rows.map((row) => row.original)

  if (rows.length === 0) {
    return (
      <Empty className="border">
        <EmptyHeader>
          <EmptyMedia variant="icon">
            <IconTag />
          </EmptyMedia>
          <EmptyTitle>No wristbands yet</EmptyTitle>
          <EmptyDescription>
            Add a wristband with its category, quantity and add-ons.
          </EmptyDescription>
        </EmptyHeader>
        {emptyAction && <EmptyContent>{emptyAction}</EmptyContent>}
      </Empty>
    )
  }

  return (
    <div className="@container/data-table flex flex-col gap-4">
      <DataTableToolbar>
        <DataTableViews
          value={tab}
          onValueChange={(next) => {
            setTab(next)
            table.resetRowSelection()
          }}
          views={STATUS_TABS.map((value) => ({
            value,
            label: TAB_LABELS[value],
            count: counts[value],
          }))}
        />
        <div className="flex items-center gap-2">
          {selected.length > 0 && (
            <Button
              variant="outline"
              size="sm"
              className="text-destructive"
              onClick={() => setToDelete(selected)}
            >
              <IconTrash data-icon="inline-start" />
              Delete {selected.length}
            </Button>
          )}
          <DataTableColumnsMenu table={table} />
          {action}
        </div>
      </DataTableToolbar>
      <DataTable table={table} emptyMessage="No wristbands with this status." />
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
  const list = wristbands ?? []
  const single = list.length === 1 ? list[0] : null
  const question = single
    ? `Delete “${single.name}”? This cannot be undone.`
    : `Delete ${list.length} wristbands? This cannot be undone.`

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
            {single ? "Delete wristband" : "Delete wristbands"}
          </AlertDialogTitle>
          <AlertDialogDescription>{question}</AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel disabled={remove.isPending}>
            Cancel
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
                        ? `Wristband “${single.name}” deleted`
                        : `${list.length} wristbands deleted`
                    )
                    onDone(true)
                  },
                  onError: (error) => {
                    toast.error(commandErrorMessage(error))
                    onDone(true)
                  },
                }
              )
            }
          >
            {remove.isPending && <Spinner data-icon="inline-start" />}
            Delete
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}
