import { useMemo, useState } from "react"
import { Link } from "@tanstack/react-router"
import { createColumnHelper, useTable } from "@tanstack/react-table"
import { IconArrowsSort, IconSearch, IconTrash } from "@tabler/icons-react"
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
import { Button } from "@workspace/ui/components/button"
import {
  DropdownMenuItem,
  DropdownMenuSeparator,
} from "@workspace/ui/components/dropdown-menu"
import {
  InputGroup,
  InputGroupAddon,
  InputGroupInput,
} from "@workspace/ui/components/input-group"
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@workspace/ui/components/select"
import { Spinner } from "@workspace/ui/components/spinner"

import { deleteQuestion } from "./delete-question"
import { useDeleteProjects } from "./queries"
import { WristbandDialog } from "./wristband-dialog"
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
import type { ProjectDto } from "@/lib/ipc/bindings"
import { formatCount, formatDate } from "@/lib/format"
import { commandErrorMessage } from "@/lib/ipc/errors"

const columnHelper = createColumnHelper<DataTableFeatures, ProjectDto>()

interface RowHandlers {
  onAddWristband: (row: ProjectDto) => void
  onDelete: (rows: Array<ProjectDto>) => void
}

function buildColumns({ onAddWristband, onDelete }: RowHandlers) {
  return columnHelper.columns([
    selectColumn<ProjectDto>(),
    columnHelper.accessor("name", {
      header: "Project",
      cell: ({ row }) => (
        <Link
          to="/projects/$projectId"
          params={{ projectId: row.original.id }}
          className="font-medium underline-offset-4 hover:underline"
        >
          {row.original.name}
        </Link>
      ),
      enableHiding: false,
    }),
    columnHelper.accessor("description", {
      header: "Description",
      cell: ({ getValue }) => (
        <span className="block max-w-md truncate text-muted-foreground">
          {getValue() || "—"}
        </span>
      ),
    }),
    columnHelper.accessor("wristbandCount", {
      header: "Wristbands",
      cell: ({ getValue }) => formatCount(getValue()),
      meta: { className: "tabular-nums" },
    }),
    columnHelper.accessor("createdAtMs", {
      header: "Created",
      cell: ({ getValue }) => formatDate(getValue()),
      meta: { className: "tabular-nums" },
    }),
    columnHelper.accessor("updatedAtMs", {
      header: "Updated",
      cell: ({ getValue }) => formatDate(getValue()),
      meta: { className: "tabular-nums" },
    }),
    columnHelper.display({
      id: "actions",
      cell: ({ row }) => {
        const params = { projectId: row.original.id }
        return (
          <RowActions label={`Actions for ${row.original.name}`}>
            <DropdownMenuItem
              render={<Link to="/projects/$projectId" params={params} />}
            >
              Open
            </DropdownMenuItem>
            <DropdownMenuItem onClick={() => onAddWristband(row.original)}>
              Add wristband…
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
      meta: { className: "w-px" },
    }),
  ])
}

const matches = (project: ProjectDto, query: string) =>
  `${project.name}\n${project.description}`.toLowerCase().includes(query)

const byName = (a: ProjectDto, b: ProjectDto) =>
  a.name.localeCompare(b.name, undefined, { sensitivity: "base" })

/** A timestamp for sorting; a missing one sorts as the oldest. */
const ms = (value: number | null) => value ?? 0

/** The "Sort by" choices; each breaks ties by name. */
const SORTS = {
  updated: {
    label: "Last updated",
    compare: (a: ProjectDto, b: ProjectDto) =>
      ms(b.updatedAtMs) - ms(a.updatedAtMs),
  },
  created: {
    label: "Newest",
    compare: (a: ProjectDto, b: ProjectDto) =>
      ms(b.createdAtMs) - ms(a.createdAtMs),
  },
  oldest: {
    label: "Oldest",
    compare: (a: ProjectDto, b: ProjectDto) =>
      ms(a.createdAtMs) - ms(b.createdAtMs),
  },
  name: { label: "Name (A–Z)", compare: () => 0 },
  wristbands: {
    label: "Most wristbands",
    compare: (a: ProjectDto, b: ProjectDto) =>
      b.wristbandCount - a.wristbandCount,
  },
} satisfies Record<
  string,
  { label: string; compare: (a: ProjectDto, b: ProjectDto) => number }
>

type SortKey = keyof typeof SORTS
const SORT_KEYS = Object.keys(SORTS) as Array<SortKey>
const isSortKey = (value: unknown): value is SortKey =>
  typeof value === "string" && value in SORTS

interface ProjectsTableProps {
  rows: Array<ProjectDto>
  /** A toolbar button, for example "New Project". */
  action?: React.ReactNode
}

/** Every project with a filter, sort, row actions, selection and pages. */
export function ProjectsTable({ rows, action }: ProjectsTableProps) {
  const [filter, setFilter] = useState("")
  const [sort, setSort] = useState<SortKey>("updated")
  const [toDelete, setToDelete] = useState<Array<ProjectDto> | null>(null)
  const query = filter.trim().toLowerCase()
  const visible = useMemo(() => {
    const kept = query ? rows.filter((row) => matches(row, query)) : rows
    const { compare } = SORTS[sort]
    return [...kept].sort((a, b) => compare(a, b) || byName(a, b))
  }, [rows, query, sort])
  const [addingTo, setAddingTo] = useState<ProjectDto | null>(null)
  const columns = useMemo(
    () => buildColumns({ onAddWristband: setAddingTo, onDelete: setToDelete }),
    []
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

  return (
    <div className="@container/data-table flex flex-col gap-4">
      <DataTableToolbar>
        <InputGroup className="h-8 w-full max-w-72">
          <InputGroupAddon>
            <IconSearch />
          </InputGroupAddon>
          <InputGroupInput
            aria-label="Filter projects"
            placeholder="Filter projects…"
            value={filter}
            onChange={(event) => {
              setFilter(event.target.value)
              table.resetRowSelection()
            }}
          />
        </InputGroup>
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
          <Select
            value={sort}
            onValueChange={(next) => {
              if (isSortKey(next)) {
                setSort(next)
                table.setPageIndex(0)
              }
            }}
            items={SORT_KEYS.map((key) => ({
              label: SORTS[key].label,
              value: key,
            }))}
          >
            <SelectTrigger size="sm" aria-label="Sort by" className="w-fit">
              <IconArrowsSort />
              <span className="hidden text-muted-foreground lg:inline">
                Sort by
              </span>
              <SelectValue />
            </SelectTrigger>
            <SelectContent align="end" alignItemWithTrigger={false}>
              <SelectGroup>
                {SORT_KEYS.map((key) => (
                  <SelectItem key={key} value={key}>
                    {SORTS[key].label}
                  </SelectItem>
                ))}
              </SelectGroup>
            </SelectContent>
          </Select>
          <DataTableColumnsMenu table={table} />
          {action}
        </div>
      </DataTableToolbar>
      <DataTable table={table} emptyMessage="No projects match the filter." />
      <DataTablePagination table={table} />
      {addingTo && (
        <WristbandDialog
          projectId={addingTo.id}
          open
          onOpenChange={(open) => {
            if (!open) setAddingTo(null)
          }}
        />
      )}
      <DeleteProjectsDialog
        projects={toDelete}
        onDone={(deleted) => {
          setToDelete(null)
          if (deleted) table.resetRowSelection()
        }}
      />
    </div>
  )
}

interface DeleteProjectsDialogProps {
  projects: Array<ProjectDto> | null
  onDone: (deleted: boolean) => void
}

function DeleteProjectsDialog({ projects, onDone }: DeleteProjectsDialogProps) {
  const remove = useDeleteProjects()
  const list = projects ?? []
  const single = list.length === 1 ? list[0] : null

  return (
    <AlertDialog
      open={projects !== null}
      onOpenChange={(open) => {
        if (!open && !remove.isPending) onDone(false)
      }}
    >
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>
            {single ? "Delete project" : "Delete projects"}
          </AlertDialogTitle>
          <AlertDialogDescription>
            {deleteQuestion(list)}
          </AlertDialogDescription>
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
                list.map((project) => project.id),
                {
                  onSuccess: () => {
                    toast.success(
                      single
                        ? `Project “${single.name}” deleted`
                        : `${list.length} projects deleted`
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
