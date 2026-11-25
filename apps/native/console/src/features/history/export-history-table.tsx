import { useMemo, useState } from "react"
import { Link } from "@tanstack/react-router"
import { createColumnHelper, useTable } from "@tanstack/react-table"
import {
  IconRefresh,
  IconRowInsertBottom,
  IconSearch,
  IconStack2,
} from "@tabler/icons-react"
import { Badge } from "@workspace/ui/components/badge"
import { DropdownMenuItem } from "@workspace/ui/components/dropdown-menu"
import {
  InputGroup,
  InputGroupAddon,
  InputGroupInput,
} from "@workspace/ui/components/input-group"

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
import type { HistoryRunDto, ScopeDto } from "@/lib/ipc/bindings"
import { translate, useT } from "@/lib/i18n"
import type { MessageKey, T } from "@/lib/i18n"

const columnHelper = createColumnHelper<DataTableFeatures, HistoryRunDto>()

const SCOPE_LABEL: Record<ScopeDto, MessageKey> = {
  all: "history.scope.all",
  newRows: "history.scope.newRows",
  reprint: "history.scope.reprint",
}

const SCOPE_ICON: Record<ScopeDto, React.ReactNode> = {
  all: <IconStack2 />,
  newRows: <IconRowInsertBottom />,
  reprint: <IconRefresh />,
}

/** The view tabs: every run, or the runs of one print scope. */
type View = "every" | ScopeDto
const VIEWS: ReadonlyArray<View> = ["every", "all", "newRows", "reprint"]

const range = (first: number, last: number, t: T) =>
  first === last ? t.count(first) : `${t.count(first)}–${t.count(last)}`

/** A name, or "Deleted" (muted) when its project or wristband is gone. */
function NameOrDeleted({ name }: { name: string | null | undefined }) {
  const t = useT()
  return name ? (
    <span>{name}</span>
  ) : (
    <span className="text-muted-foreground italic">{t("history.deleted")}</span>
  )
}

const buildColumns = (t: T) =>
  columnHelper.columns([
    selectColumn<HistoryRunDto>(),
    columnHelper.accessor("generatedAtMs", {
      header: t("history.generated"),
      cell: ({ getValue }) => t.dateTime(getValue()),
      enableHiding: false,
      meta: { className: "tabular-nums whitespace-nowrap" },
    }),
    columnHelper.accessor("projectName", {
      header: t("projects.project"),
      cell: ({ row }) =>
        row.original.projectName ? (
          <Link
            to="/projects/$projectId"
            params={{ projectId: row.original.projectId }}
            className="underline-offset-4 hover:underline"
          >
            {row.original.projectName}
          </Link>
        ) : (
          <NameOrDeleted name={null} />
        ),
    }),
    columnHelper.accessor("wristbandName", {
      header: t("wristband.wristband"),
      cell: ({ row }) =>
        row.original.wristbandName && row.original.projectName ? (
          <Link
            to="/projects/$projectId/wristbands/$wristbandId"
            params={{
              projectId: row.original.projectId,
              wristbandId: row.original.wristbandId,
            }}
            className="font-medium underline-offset-4 hover:underline"
          >
            {row.original.wristbandName}
          </Link>
        ) : (
          <NameOrDeleted name={row.original.wristbandName} />
        ),
      enableHiding: false,
    }),
    columnHelper.accessor("scope", {
      header: t("history.print"),
      cell: ({ getValue }) => (
        <Badge variant="outline" className="px-1.5 text-muted-foreground">
          {SCOPE_ICON[getValue()]}
          {t(SCOPE_LABEL[getValue()])}
        </Badge>
      ),
    }),
    columnHelper.display({
      id: "rows",
      header: t("history.rows"),
      cell: ({ row }) => range(row.original.firstRow, row.original.lastRow, t),
      meta: { label: t("history.rows"), className: "tabular-nums" },
    }),
    columnHelper.display({
      id: "sheets",
      header: t("history.sheets"),
      cell: ({ row }) =>
        `PAGE. ${range(row.original.firstSheet, row.original.lastSheet, t)}`,
      meta: {
        label: t("history.sheets"),
        className: "tabular-nums whitespace-nowrap",
      },
    }),
    columnHelper.display({
      id: "sheetCount",
      header: t("history.sheetCount"),
      cell: ({ row }) =>
        t.count(row.original.lastSheet - row.original.firstSheet + 1),
      meta: { label: t("history.sheetCount"), className: "tabular-nums" },
    }),
    columnHelper.display({
      id: "actions",
      cell: ({ row }) => <RunActions run={row.original} />,
      enableHiding: false,
      meta: { className: "w-px" },
    }),
  ])

/** The ⋮ menu of a run: open its wristband or its data, while they exist. */
function RunActions({ run }: { run: HistoryRunDto }) {
  const t = useT()
  const label = run.wristbandName
    ? t("common.actionsFor", { name: run.wristbandName })
    : t("history.actionsForDeleted")
  if (!run.projectName || !run.wristbandName) {
    return (
      <RowActions label={label}>
        <DropdownMenuItem disabled>
          {t("history.openWristband")}
        </DropdownMenuItem>
        <DropdownMenuItem disabled>{t("history.openData")}</DropdownMenuItem>
      </RowActions>
    )
  }
  const params = { projectId: run.projectId, wristbandId: run.wristbandId }
  return (
    <RowActions label={label}>
      <DropdownMenuItem
        render={
          <Link
            to="/projects/$projectId/wristbands/$wristbandId"
            params={params}
          />
        }
      >
        {t("history.openWristband")}
      </DropdownMenuItem>
      <DropdownMenuItem
        render={
          <Link
            to="/projects/$projectId/wristbands/$wristbandId/data"
            params={params}
          />
        }
      >
        {t("history.openData")}
      </DropdownMenuItem>
    </RowActions>
  )
}

const matches = (run: HistoryRunDto, query: string) => {
  // A deleted name matches "deleted" in English and in the UI language.
  const deleted = `deleted ${translate("history.deleted")}`
  return `${run.projectName ?? deleted}\n${run.wristbandName ?? deleted}`
    .toLowerCase()
    .includes(query)
}

/**
 * Every Generate run, newest first: print-scope views, a name filter,
 * selection and pages.
 */
export function ExportHistoryTable({ rows }: { rows: Array<HistoryRunDto> }) {
  const [view, setView] = useState<View>("every")
  const [filter, setFilter] = useState("")
  const t = useT()
  const columns = useMemo(() => buildColumns(t), [t])
  const query = filter.trim().toLowerCase()
  const named = useMemo(
    () => (query ? rows.filter((row) => matches(row, query)) : rows),
    [rows, query]
  )
  const visible = useMemo(
    () =>
      view === "every" ? named : named.filter((row) => row.scope === view),
    [named, view]
  )
  const table = useTable({
    features: dataTableFeatures,
    data: visible,
    columns,
    getRowId: (row) => row.id,
    enableRowSelection: true,
    initialState: { pagination: { pageIndex: 0, pageSize: 10 } },
  })
  // A new view or filter starts over: first page, nothing selected.
  const restart = () => {
    table.resetRowSelection()
    table.setPageIndex(0)
  }

  return (
    <div className="@container/data-table flex flex-col gap-4">
      <DataTableToolbar>
        <DataTableViews
          value={view}
          onValueChange={(next) => {
            setView(next)
            restart()
          }}
          views={VIEWS.map((value) => ({
            value,
            label: t(value === "every" ? "common.all" : SCOPE_LABEL[value]),
            count:
              value === "every"
                ? named.length
                : named.filter((row) => row.scope === value).length,
          }))}
        />
        <div className="flex items-center gap-2">
          <InputGroup className="h-8 w-56">
            <InputGroupAddon>
              <IconSearch />
            </InputGroupAddon>
            <InputGroupInput
              aria-label={t("history.filter")}
              placeholder={t("history.filterPlaceholder")}
              value={filter}
              onChange={(event) => {
                setFilter(event.target.value)
                restart()
              }}
            />
          </InputGroup>
          <DataTableColumnsMenu table={table} />
        </div>
      </DataTableToolbar>
      <DataTable table={table} emptyMessage={t("history.noMatch")} />
      <DataTablePagination table={table} />
    </div>
  )
}
