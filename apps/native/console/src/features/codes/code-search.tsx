import { useDeferredValue, useMemo, useState } from "react"
import { useQuery } from "@tanstack/react-query"
import { Link } from "@tanstack/react-router"
import { createColumnHelper, useTable } from "@tanstack/react-table"
import {
  IconCircleCheckFilled,
  IconCircleX,
  IconCopy,
  IconSearch,
} from "@tabler/icons-react"
import { toast } from "sonner"
import { Badge } from "@workspace/ui/components/badge"
import { Button } from "@workspace/ui/components/button"
import { DropdownMenuItem } from "@workspace/ui/components/dropdown-menu"
import {
  InputGroup,
  InputGroupAddon,
  InputGroupInput,
} from "@workspace/ui/components/input-group"
import { Spinner } from "@workspace/ui/components/spinner"

import { MIN_SEARCH, codeSearchQuery } from "./queries"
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
import type {
  CodeMatchDto,
  CodeSourceDto,
  CodeStatusDto,
} from "@/lib/ipc/bindings"
import { formatCount, formatDateTime } from "@/lib/format"
import { commandErrorMessage } from "@/lib/ipc/errors"

const SOURCE_LABEL: Record<CodeSourceDto, string> = {
  generated: "Generated",
  imported: "Imported",
  manual: "Manual",
}

/** The view tabs: every match, or the matches of one status. */
type View = "all" | CodeStatusDto
const VIEWS: ReadonlyArray<{ value: View; label: string }> = [
  { value: "all", label: "All" },
  { value: "active", label: "Active" },
  { value: "retired", label: "Retired" },
]

const copy = (text: string, done: string, failed: string) => {
  navigator.clipboard
    .writeText(text)
    .then(() => toast.success(done))
    .catch(() => toast.error(failed))
}

function Deleted() {
  return <span className="text-muted-foreground italic">Deleted</span>
}

const columnHelper = createColumnHelper<DataTableFeatures, CodeMatchDto>()

const columns = columnHelper.columns([
  selectColumn<CodeMatchDto>(),
  columnHelper.accessor("code", {
    header: "Code",
    enableHiding: false,
    meta: { cellClassName: "font-mono font-medium" },
  }),
  columnHelper.accessor("status", {
    header: "Status",
    cell: ({ row }) =>
      row.original.status === "active" ? (
        <Badge variant="outline" className="px-1.5 text-muted-foreground">
          <IconCircleCheckFilled className="fill-green-500 dark:fill-green-400" />
          Active
        </Badge>
      ) : (
        <Badge
          variant="outline"
          className="px-1.5 text-muted-foreground"
          title={
            row.original.retiredAtMs
              ? `Retired ${formatDateTime(row.original.retiredAtMs)}`
              : undefined
          }
        >
          <IconCircleX />
          Retired
        </Badge>
      ),
  }),
  columnHelper.accessor("projectName", {
    header: "Project",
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
        <Deleted />
      ),
  }),
  columnHelper.accessor("wristbandName", {
    header: "Wristband",
    cell: ({ row }) =>
      row.original.wristbandName && row.original.projectName ? (
        <Link
          to="/projects/$projectId/wristbands/$wristbandId/data"
          params={{
            projectId: row.original.projectId,
            wristbandId: row.original.wristbandId,
          }}
          className="font-medium underline-offset-4 hover:underline"
        >
          {row.original.wristbandName}
        </Link>
      ) : (
        <Deleted />
      ),
  }),
  columnHelper.accessor("row", {
    header: "Row",
    cell: ({ getValue }) => {
      const row = getValue()
      return row ? formatCount(row) : "—"
    },
    meta: { className: "tabular-nums" },
  }),
  columnHelper.accessor("source", {
    header: "Source",
    cell: ({ getValue }) => SOURCE_LABEL[getValue()],
    meta: { cellClassName: "text-muted-foreground" },
  }),
  columnHelper.accessor("issuedAtMs", {
    header: "Issued",
    cell: ({ getValue }) => formatDateTime(getValue()),
    meta: { className: "whitespace-nowrap tabular-nums" },
  }),
  columnHelper.display({
    id: "actions",
    cell: ({ row }) => <CodeActions code={row.original} />,
    enableHiding: false,
    meta: { className: "w-px" },
  }),
])

/** The ⋮ menu of a code: copy it, or open its wristband's data. */
function CodeActions({ code }: { code: CodeMatchDto }) {
  return (
    <RowActions label={`Actions for ${code.code}`}>
      <DropdownMenuItem
        onClick={() =>
          copy(code.code, "Code copied", "Couldn't copy the code.")
        }
      >
        Copy code
      </DropdownMenuItem>
      {code.projectName && code.wristbandName ? (
        <DropdownMenuItem
          render={
            <Link
              to="/projects/$projectId/wristbands/$wristbandId/data"
              params={{
                projectId: code.projectId,
                wristbandId: code.wristbandId,
              }}
            />
          }
        >
          Open data
        </DropdownMenuItem>
      ) : (
        <DropdownMenuItem disabled>Open data</DropdownMenuItem>
      )}
    </RowActions>
  )
}

/** A search box over every UID issued on this PC, with the matches. */
export function CodeSearch() {
  const [text, setText] = useState("")
  const query = useDeferredValue(text.trim())
  const search = useQuery(codeSearchQuery(query))
  const short = query.length < MIN_SEARCH

  return (
    <div className="flex flex-col gap-4">
      <InputGroup className="h-9 w-full max-w-md">
        <InputGroupAddon>
          <IconSearch />
        </InputGroupAddon>
        <InputGroupInput
          aria-label="Search codes"
          placeholder="Search a code, for example VIP-1E7B…"
          autoComplete="off"
          spellCheck={false}
          className="font-mono"
          value={text}
          onChange={(event) => setText(event.target.value)}
        />
        {search.isFetching && (
          <InputGroupAddon align="inline-end">
            <Spinner />
          </InputGroupAddon>
        )}
      </InputGroup>

      {short ? (
        <p className="text-sm text-muted-foreground">
          Type at least {MIN_SEARCH} characters of a code.
        </p>
      ) : search.isError ? (
        <p className="text-sm text-destructive" role="alert">
          {commandErrorMessage(search.error)}
        </p>
      ) : search.data && search.data.matches.length === 0 ? (
        <p className="text-sm text-muted-foreground" data-slot="no-codes">
          No issued code contains “{query.toUpperCase()}”.
        </p>
      ) : search.data ? (
        // Keyed by the search: a new search starts on page 1, unselected.
        <CodeMatches
          key={query}
          matches={search.data.matches}
          more={search.data.more}
        />
      ) : null}
    </div>
  )
}

interface CodeMatchesProps {
  matches: Array<CodeMatchDto>
  /** True when the search stopped at its cap. */
  more: boolean
}

/** The matches: status views, selection with Copy codes, and pages. */
function CodeMatches({ matches, more }: CodeMatchesProps) {
  const [view, setView] = useState<View>("all")
  const visible = useMemo(
    () =>
      view === "all"
        ? matches
        : matches.filter((match) => match.status === view),
    [matches, view]
  )
  const table = useTable({
    features: dataTableFeatures,
    data: visible,
    columns,
    getRowId: (row) => `${row.code}-${row.wristbandId}`,
    enableRowSelection: true,
    initialState: { pagination: { pageIndex: 0, pageSize: 10 } },
  })
  const selected = table.getSelectedRowModel().rows.map((row) => row.original)
  // A new view starts over: first page, nothing selected.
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
          views={VIEWS.map(({ value, label }) => ({
            value,
            label,
            count:
              value === "all"
                ? matches.length
                : matches.filter((match) => match.status === value).length,
          }))}
        />
        <div className="flex items-center gap-2">
          {selected.length > 0 && (
            <Button
              variant="outline"
              size="sm"
              onClick={() =>
                copy(
                  selected.map((match) => match.code).join("\n"),
                  selected.length === 1 ? "Code copied" : "Codes copied",
                  "Couldn't copy the codes."
                )
              }
            >
              <IconCopy data-icon="inline-start" />
              Copy {formatCount(selected.length)}{" "}
              {selected.length === 1 ? "code" : "codes"}
            </Button>
          )}
          <DataTableColumnsMenu table={table} />
        </div>
      </DataTableToolbar>
      <DataTable table={table} emptyMessage="No codes with this status." />
      <DataTablePagination table={table} />
      {more && (
        <p className="text-sm text-muted-foreground">
          Showing the first {formatCount(matches.length)}. Type more of the
          code.
        </p>
      )}
    </div>
  )
}
