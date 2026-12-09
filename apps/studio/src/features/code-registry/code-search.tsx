import { useDeferredValue, useMemo, useState } from "react"
import { useQuery } from "@tanstack/react-query"
import { Link } from "@tanstack/react-router"
import { createColumnHelper, useTable } from "@tanstack/react-table"
import {
  IconCircleCheckFilled,
  IconCircleX,
  IconCopy,
  IconQrcode,
  IconSearch,
  IconSearchOff,
  IconX,
} from "@tabler/icons-react"
import { toast } from "sonner"
import { Badge } from "@kemxtri/ui/components/badge"
import { Button } from "@kemxtri/ui/components/button"
import { DropdownMenuItem } from "@kemxtri/ui/components/dropdown-menu"
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@kemxtri/ui/components/empty"
import {
  InputGroup,
  InputGroupAddon,
  InputGroupButton,
  InputGroupInput,
} from "@kemxtri/ui/components/input-group"
import { Spinner } from "@kemxtri/ui/components/spinner"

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
import { translate, useT } from "@/lib/i18n"
import type { MessageKey, T } from "@/lib/i18n"
import { commandErrorMessage } from "@/lib/ipc/errors"

const SOURCE_LABEL: Record<CodeSourceDto, MessageKey> = {
  generated: "registry.source.generated",
  imported: "registry.source.imported",
  manual: "registry.source.manual",
}

/** The view tabs: every match, or the matches of one status. */
type View = "all" | CodeStatusDto
const VIEWS: ReadonlyArray<{ value: View; labelKey: MessageKey }> = [
  { value: "all", labelKey: "common.all" },
  { value: "active", labelKey: "registry.active" },
  { value: "retired", labelKey: "registry.retired" },
]

const copy = (text: string, done: MessageKey, failed: MessageKey) => {
  // One code per line, tab-free and formula-safe for spreadsheet pastes.
  const safe = text
    .split("\n")
    .map((line) => {
      const flat = line.replace(/[\t\r]/g, " ")
      return /^[=+\-@]/.test(flat) ? `'${flat}` : flat
    })
    .join("\n")
  navigator.clipboard
    .writeText(safe)
    .then(() => toast.success(translate(done)))
    .catch(() => toast.error(translate(failed)))
}

function Deleted() {
  const t = useT()
  return (
    <span className="text-muted-foreground italic">{t("history.deleted")}</span>
  )
}

const columnHelper = createColumnHelper<DataTableFeatures, CodeMatchDto>()

const buildColumns = (t: T) =>
  columnHelper.columns([
    selectColumn<CodeMatchDto>(),
    columnHelper.accessor("code", {
      header: t("registry.code"),
      enableHiding: false,
      meta: { cellClassName: "font-mono font-medium" },
    }),
    columnHelper.accessor("status", {
      header: t("common.status"),
      cell: ({ row }) =>
        row.original.status === "active" ? (
          <Badge variant="outline" className="px-1.5 text-muted-foreground">
            <IconCircleCheckFilled className="fill-green-500 dark:fill-green-400" />
            {t("registry.active")}
          </Badge>
        ) : (
          <Badge
            variant="outline"
            className="px-1.5 text-muted-foreground"
            title={
              row.original.retiredAtMs
                ? t("registry.retiredAt", {
                    date: t.dateTime(row.original.retiredAtMs),
                  })
                : undefined
            }
          >
            <IconCircleX />
            {t("registry.retired")}
          </Badge>
        ),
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
          <Deleted />
        ),
    }),
    columnHelper.accessor("wristbandName", {
      header: t("wristband.wristband"),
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
      header: t("registry.row"),
      cell: ({ getValue }) => {
        const row = getValue()
        return row ? t.count(row) : "—"
      },
      meta: { className: "tabular-nums" },
    }),
    columnHelper.accessor("source", {
      header: t("registry.source"),
      cell: ({ getValue }) => t(SOURCE_LABEL[getValue()]),
      meta: { cellClassName: "text-muted-foreground" },
    }),
    columnHelper.accessor("issuedAtMs", {
      header: t("registry.issued"),
      cell: ({ getValue }) => t.dateTime(getValue()),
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
  const t = useT()
  return (
    <RowActions label={t("common.actionsFor", { name: code.code })}>
      <DropdownMenuItem
        onClick={() =>
          copy(code.code, "registry.codeCopied", "registry.codeNotCopied")
        }
      >
        {t("registry.copyCode")}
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
          {t("history.openData")}
        </DropdownMenuItem>
      ) : (
        <DropdownMenuItem disabled>{t("history.openData")}</DropdownMenuItem>
      )}
    </RowActions>
  )
}

/**
 * A search over every UID issued on this PC, with the matches. Focused on
 * arrival, so a scanned or typed code goes straight in.
 */
export function CodeSearch() {
  const [text, setText] = useState("")
  const query = useDeferredValue(text.trim())
  const search = useQuery(codeSearchQuery(query))
  const short = query.length < MIN_SEARCH
  const t = useT()

  return (
    <section className="flex flex-col gap-4">
      <h2 className="font-heading text-lg font-medium">
        {t("registry.lookUp")}
      </h2>
      <InputGroup className="h-10 w-full">
        <InputGroupAddon>
          <IconSearch />
        </InputGroupAddon>
        <InputGroupInput
          aria-label={t("registry.search")}
          placeholder={t("registry.searchPlaceholder")}
          autoComplete="off"
          autoFocus
          spellCheck={false}
          className="font-mono"
          value={text}
          onChange={(event) => setText(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Escape") setText("")
          }}
        />
        {(search.isFetching || text !== "") && (
          <InputGroupAddon align="inline-end">
            {search.isFetching ? (
              <Spinner />
            ) : (
              <InputGroupButton
                size="icon-xs"
                aria-label={t("registry.clear")}
                onClick={() => setText("")}
              >
                <IconX />
              </InputGroupButton>
            )}
          </InputGroupAddon>
        )}
      </InputGroup>

      {short ? (
        <Empty className="border border-dashed">
          <EmptyHeader>
            <EmptyMedia variant="icon">
              <IconQrcode />
            </EmptyMedia>
            <EmptyTitle>{t("registry.findTitle")}</EmptyTitle>
            <EmptyDescription>
              {t("registry.findHint", { count: MIN_SEARCH })}
            </EmptyDescription>
          </EmptyHeader>
        </Empty>
      ) : search.isError ? (
        <p className="text-sm text-destructive" role="alert">
          {commandErrorMessage(search.error)}
        </p>
      ) : search.data && search.data.matches.length === 0 ? (
        <Empty className="border border-dashed">
          <EmptyHeader>
            <EmptyMedia variant="icon">
              <IconSearchOff />
            </EmptyMedia>
            <EmptyTitle>{t("registry.noMatchTitle")}</EmptyTitle>
            <EmptyDescription>
              {t("registry.noMatch", { query: query.toUpperCase() })}
            </EmptyDescription>
          </EmptyHeader>
        </Empty>
      ) : search.data ? (
        // Keyed by the search: a new search starts on page 1, unselected.
        <CodeMatches
          key={query}
          matches={search.data.matches}
          more={search.data.more}
        />
      ) : null}
    </section>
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
  const t = useT()
  const columns = useMemo(() => buildColumns(t), [t])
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
          views={VIEWS.map(({ value, labelKey }) => ({
            value,
            label: t(labelKey),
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
                  selected.length === 1
                    ? "registry.codeCopied"
                    : "registry.codesCopied",
                  "registry.codesNotCopied"
                )
              }
            >
              <IconCopy data-icon="inline-start" />
              {t("registry.copyCount", { count: selected.length })}
            </Button>
          )}
          <DataTableColumnsMenu table={table} />
        </div>
      </DataTableToolbar>
      <DataTable table={table} emptyMessage={t("registry.noStatusMatch")} />
      <DataTablePagination table={table} />
      {more && (
        <p className="text-sm text-muted-foreground">
          {t("registry.capped", { count: matches.length })}
        </p>
      )}
    </div>
  )
}
