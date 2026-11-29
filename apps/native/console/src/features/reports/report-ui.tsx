import { useId } from "react"
import type { ReactNode } from "react"
import { Empty, EmptyHeader, EmptyTitle } from "@workspace/ui/components/empty"
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@workspace/ui/components/table"
import { cn } from "@workspace/ui/lib/utils"

import { useT } from "@/lib/i18n"

export function Snapshot({
  code,
  name,
}: {
  code: string | null
  name: string
}) {
  return (
    <span className="flex flex-wrap items-baseline gap-x-2">
      {code && (
        <span className="font-mono text-xs text-muted-foreground">{code}</span>
      )}
      <span className="font-medium">{name}</span>
    </span>
  )
}

export function ReportSummary({
  items,
  className,
}: {
  items: ReadonlyArray<{ label: string; value: ReactNode; emphasize?: boolean }>
  className?: string
}) {
  return (
    <dl
      className={cn(
        "report-summary grid grid-cols-[repeat(auto-fit,minmax(min(100%,8rem),1fr))] gap-4 rounded-lg border p-4",
        className
      )}
    >
      {items.map(({ label, value, emphasize }) => (
        <div className="min-w-0" key={label}>
          <dt className="text-sm text-muted-foreground">{label}</dt>
          <dd
            className={cn(
              "mt-1 text-base font-medium wrap-anywhere tabular-nums",
              emphasize && "font-semibold"
            )}
          >
            {value}
          </dd>
        </div>
      ))}
    </dl>
  )
}

export function ReportSection({
  title,
  total,
  children,
}: {
  title: ReactNode
  total?: ReactNode
  children: ReactNode
}) {
  const id = useId()
  return (
    <section aria-labelledby={id} className="flex min-w-0 flex-col gap-2">
      <div className="flex flex-wrap items-baseline justify-between gap-2">
        <h2 id={id} className="font-heading text-lg font-semibold">
          {title}
        </h2>
        {total && <p className="text-sm font-semibold tabular-nums">{total}</p>}
      </div>
      {children}
    </section>
  )
}

export type ReportColumn<TRow> = {
  label: string
  numeric?: boolean
  cell: (row: TRow) => ReactNode
}

export function ReportTable<TRow>({
  rows,
  rowKey,
  columns,
  empty,
}: {
  rows: ReadonlyArray<TRow>
  rowKey: (row: TRow) => string
  columns: ReadonlyArray<ReportColumn<TRow>>
  empty?: string
}) {
  const t = useT()
  if (rows.length === 0) {
    return (
      <Empty className="rounded-lg border p-4 md:p-5">
        <EmptyHeader>
          <EmptyTitle className="text-sm">
            {empty ?? t("reports.noRows")}
          </EmptyTitle>
        </EmptyHeader>
      </Empty>
    )
  }
  return (
    <div className="report-table overflow-hidden rounded-lg border [contain:inline-size]">
      <Table>
        <TableHeader className="bg-muted/50">
          <TableRow>
            {columns.map(({ label, numeric }) => (
              <TableHead
                key={label}
                scope="col"
                className={cn(numeric && "text-right")}
              >
                {label}
              </TableHead>
            ))}
          </TableRow>
        </TableHeader>
        <TableBody>
          {rows.map((row) => (
            <TableRow key={rowKey(row)}>
              {columns.map(({ label, numeric, cell }) => (
                <TableCell
                  key={label}
                  className={cn(numeric && "text-right tabular-nums")}
                >
                  {cell(row)}
                </TableCell>
              ))}
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </div>
  )
}
