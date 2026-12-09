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
} from "@kemxtri/ui/components/alert-dialog"
import { Button } from "@kemxtri/ui/components/button"
import {
  DropdownMenuItem,
  DropdownMenuSeparator,
} from "@kemxtri/ui/components/dropdown-menu"
import {
  InputGroup,
  InputGroupAddon,
  InputGroupInput,
} from "@kemxtri/ui/components/input-group"
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@kemxtri/ui/components/select"
import { Spinner } from "@kemxtri/ui/components/spinner"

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
import { translate, useT } from "@/lib/i18n"
import type { MessageKey, T } from "@/lib/i18n"
import { commandErrorMessage } from "@/lib/ipc/errors"

const columnHelper = createColumnHelper<DataTableFeatures, ProjectDto>()

interface RowHandlers {
  onAddWristband: (row: ProjectDto) => void
  onDelete: (rows: Array<ProjectDto>) => void
}

function buildColumns({ onAddWristband, onDelete }: RowHandlers, t: T) {
  return columnHelper.columns([
    selectColumn<ProjectDto>(),
    columnHelper.accessor("name", {
      header: t("projects.project"),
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
      header: t("common.description"),
      cell: ({ getValue }) => (
        <span className="block max-w-md truncate text-muted-foreground">
          {getValue() || "—"}
        </span>
      ),
    }),
    columnHelper.accessor("wristbandCount", {
      header: t("projects.wristbands"),
      cell: ({ getValue }) => t.count(getValue()),
      meta: { className: "tabular-nums" },
    }),
    columnHelper.accessor("createdAtMs", {
      header: t("common.created"),
      cell: ({ getValue }) => t.date(getValue()),
      meta: { className: "tabular-nums" },
    }),
    columnHelper.accessor("updatedAtMs", {
      header: t("common.updated"),
      cell: ({ getValue }) => t.date(getValue()),
      meta: { className: "tabular-nums" },
    }),
    columnHelper.display({
      id: "actions",
      cell: ({ row }) => {
        const params = { projectId: row.original.id }
        return (
          <RowActions
            label={t("common.actionsFor", { name: row.original.name })}
          >
            <DropdownMenuItem
              render={<Link to="/projects/$projectId" params={params} />}
            >
              {t("common.open")}
            </DropdownMenuItem>
            <DropdownMenuItem onClick={() => onAddWristband(row.original)}>
              {t("projects.addWristbandEllipsis")}
            </DropdownMenuItem>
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

const matches = (project: ProjectDto, query: string) =>
  `${project.name}\n${project.description}`.toLowerCase().includes(query)

const byName = (a: ProjectDto, b: ProjectDto) =>
  a.name.localeCompare(b.name, undefined, { sensitivity: "base" })

/** A timestamp for sorting; a missing one sorts as the oldest. */
const ms = (value: number | null) => value ?? 0

/** The "Sort by" choices; each breaks ties by name. */
const SORTS = {
  updated: {
    labelKey: "projects.sort.updated",
    compare: (a: ProjectDto, b: ProjectDto) =>
      ms(b.updatedAtMs) - ms(a.updatedAtMs),
  },
  created: {
    labelKey: "projects.sort.created",
    compare: (a: ProjectDto, b: ProjectDto) =>
      ms(b.createdAtMs) - ms(a.createdAtMs),
  },
  oldest: {
    labelKey: "projects.sort.oldest",
    compare: (a: ProjectDto, b: ProjectDto) =>
      ms(a.createdAtMs) - ms(b.createdAtMs),
  },
  name: { labelKey: "projects.sort.name", compare: () => 0 },
  wristbands: {
    labelKey: "projects.sort.wristbands",
    compare: (a: ProjectDto, b: ProjectDto) =>
      b.wristbandCount - a.wristbandCount,
  },
} satisfies Record<
  string,
  {
    labelKey: MessageKey
    compare: (a: ProjectDto, b: ProjectDto) => number
  }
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
  const t = useT()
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
    () =>
      buildColumns(
        {
          onAddWristband: setAddingTo,
          onDelete: setToDelete,
        },
        t
      ),
    [t]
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
            aria-label={t("projects.filter")}
            placeholder={t("projects.filterPlaceholder")}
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
              {t("common.deleteCount", { count: selected.length })}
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
              label: t(SORTS[key].labelKey),
              value: key,
            }))}
          >
            <SelectTrigger
              size="sm"
              aria-label={t("common.sortBy")}
              className="w-fit"
            >
              <IconArrowsSort />
              <span className="hidden text-muted-foreground lg:inline">
                {t("common.sortBy")}
              </span>
              <SelectValue />
            </SelectTrigger>
            <SelectContent align="end" alignItemWithTrigger={false}>
              <SelectGroup>
                {SORT_KEYS.map((key) => (
                  <SelectItem key={key} value={key}>
                    {t(SORTS[key].labelKey)}
                  </SelectItem>
                ))}
              </SelectGroup>
            </SelectContent>
          </Select>
          <DataTableColumnsMenu table={table} />
          {action}
        </div>
      </DataTableToolbar>
      <DataTable table={table} emptyMessage={t("projects.noMatch")} />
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
  const t = useT()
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
            {single ? t("projects.deleteOne") : t("projects.deleteMany")}
          </AlertDialogTitle>
          <AlertDialogDescription>
            {deleteQuestion(list, t)}
            {list.length > 1 && (
              <span className="mt-1 block">
                {list
                  .slice(0, 5)
                  .map((project) => project.name)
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
                list.map((project) => project.id),
                {
                  onSuccess: () => {
                    toast.success(
                      single
                        ? translate("projects.deletedOne", {
                            name: single.name,
                          })
                        : translate("projects.deletedMany", {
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
