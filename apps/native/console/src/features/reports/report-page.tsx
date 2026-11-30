import { useEffect, useId, useState } from "react"
import type { ReactNode } from "react"
import { createPortal } from "react-dom"
import { useQuery } from "@tanstack/react-query"
import { IconPrinter } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import { Field, FieldLabel } from "@workspace/ui/components/field"
import { Input } from "@workspace/ui/components/input"

import { TableSkeleton } from "@/components/page-skeleton"
import {
  displayDate,
  invalidRange,
  localOffset,
  today,
} from "@/features/finance/format"
import {
  DateRangeFields,
  FinancePage,
  QueryFailure,
} from "@/features/finance/ui"
import { companyQuery } from "@/features/sales/print/company-query"
import { useT } from "@/lib/i18n"
import type { MessageKey } from "@/lib/i18n"
import type { DateRange } from "@workspace/api-client"
import "./report-print.css"

function monthRange(): DateRange {
  const now = new Date()
  const lastDay = new Date(now.getFullYear(), now.getMonth() + 1, 0).getDate()
  const month = today().slice(0, 7)
  return { from: `${month}-01`, to: `${month}-${lastDay}` }
}

export function ReportPage<TData>({
  titleKey,
  asOf = false,
  load,
  children,
}: {
  titleKey: MessageKey
  asOf?: boolean
  load: (from: string, to: string, offset: number) => Promise<TData>
  children: (data: TData, printing: boolean) => ReactNode
}) {
  const t = useT()
  const dateId = useId()
  const title = t(titleKey)
  const [dates, setDates] = useState<DateRange>(() =>
    asOf ? { from: null, to: today() } : monthRange()
  )
  const [printing, setPrinting] = useState(false)
  const reversed = invalidRange(dates)
  const from = dates.from ?? ""
  const to = dates.to ?? ""
  const complete = Boolean(to && (asOf || from))
  const enabled = complete && !reversed
  const offset = localOffset()
  const report = useQuery({
    queryKey: ["reports", titleKey, from, to, offset],
    queryFn: () => load(from, to, offset),
    networkMode: "always",
    enabled,
  })
  const company = useQuery(companyQuery)

  useEffect(() => {
    if (!printing) return
    const finish = () => setPrinting(false)
    window.addEventListener("afterprint", finish, { once: true })
    window.print()
    return () => window.removeEventListener("afterprint", finish)
  }, [printing])

  return (
    <FinancePage title={title}>
      <div className="flex flex-wrap items-end justify-between gap-3">
        {asOf ? (
          <Field className="w-40">
            <FieldLabel htmlFor={dateId}>{t("reports.asOf")}</FieldLabel>
            <Input
              id={dateId}
              type="date"
              value={to}
              onChange={(event) =>
                setDates({ from: null, to: event.target.value })
              }
            />
          </Field>
        ) : (
          <div className="w-84 max-w-full">
            <DateRangeFields dates={dates} onChange={setDates} />
          </div>
        )}
        <Button
          variant="outline"
          disabled={
            !enabled ||
            !report.data ||
            report.isFetching ||
            company.isPending ||
            printing
          }
          onClick={() => {
            if (company.data) setPrinting(true)
            else void company.refetch()
          }}
        >
          <IconPrinter data-icon="inline-start" />
          {t(
            company.isError && !company.data
              ? "sales.retryPrint"
              : "sales.print"
          )}
        </Button>
      </div>
      {reversed && (
        <p className="text-sm text-destructive" role="alert">
          {t("error.reports.invalidRange")}
        </p>
      )}
      {!complete && !reversed && (
        <p className="text-sm text-muted-foreground" role="status">
          {t(asOf ? "reports.chooseDate" : "reports.chooseRange")}
        </p>
      )}
      {enabled && report.isPending && <TableSkeleton />}
      {enabled && report.isError && (
        <QueryFailure
          error={report.error}
          retry={() => void report.refetch()}
        />
      )}
      {enabled && report.data && (
        <div className="flex flex-col gap-6" data-report-content>
          {children(report.data, false)}
        </div>
      )}
      {printing &&
        enabled &&
        report.data &&
        company.data &&
        createPortal(
          <article className="report-print">
            <header className="report-print-heading">
              <div>
                <p className="report-print-company">
                  {company.data.name || t("sales.company.fallback")}
                </p>
                {company.data.address && (
                  <p className="whitespace-pre-line">{company.data.address}</p>
                )}
                {(company.data.phone || company.data.email) && (
                  <p>
                    {[company.data.phone, company.data.email]
                      .filter(Boolean)
                      .join(" · ")}
                  </p>
                )}
                {company.data.taxId && (
                  <p>{t("sales.customerTaxId", { id: company.data.taxId })}</p>
                )}
              </div>
              <div>
                <h1>{title}</h1>
                <p>
                  {asOf
                    ? t("reports.asOfDate", { date: displayDate(to, t) })
                    : `${displayDate(from, t)} – ${displayDate(to, t)}`}
                </p>
              </div>
            </header>
            <div className="report-print-content">
              {children(report.data, true)}
            </div>
          </article>,
          document.body
        )}
    </FinancePage>
  )
}
