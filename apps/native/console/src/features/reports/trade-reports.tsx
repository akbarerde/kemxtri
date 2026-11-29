import { Link } from "@tanstack/react-router"

import { displayDate, rupiah } from "@/features/finance/format"
import { formatQty } from "@/features/inventory/format"
import { useT } from "@/lib/i18n"
import type { T } from "@/lib/i18n"
import { commands } from "@/lib/ipc/bindings"
import type {
  TradeAgingReport,
  TradeAgingDocument,
  TradeReportAmounts,
  TradeReportDocument,
  TradeReportGroup_Serialize as TradeReportGroup,
  TradeReportTotals,
} from "@/lib/ipc/bindings"
import { ReportPage } from "./report-page"
import {
  ReportSection,
  ReportSummary,
  ReportTable,
  Snapshot,
} from "./report-ui"
import type { ReportColumn } from "./report-ui"

const amountFields = [
  ["subtotalSen", "reports.subtotal"],
  ["taxSen", "reports.tax"],
  ["totalSen", "reports.total"],
  ["paidSen", "reports.paid"],
  ["outstandingSen", "reports.outstanding"],
] as const

const ageFields = [
  ["notDue", "reports.notDue"],
  ["d1to30", "reports.d1to30"],
  ["d31to60", "reports.d31to60"],
  ["d61to90", "reports.d61to90"],
  ["over90", "reports.over90"],
] as const

type TradeKind = "invoice" | "bill"

export function SalesReportPage() {
  const t = useT()
  return (
    <ReportPage titleKey="nav.report.sales" load={commands.salesReport}>
      {(report) => (
        <>
          <Totals totals={report.totals} />
          <GroupTable
            title={t("reports.byCustomer")}
            name={t("sales.customer")}
            rows={report.customers}
          />
          <GroupTable
            title={t("reports.byProject")}
            name={t("sales.project")}
            rows={report.projects}
          />
          <Documents kind="invoice" rows={report.invoices} />
          <Aging kind="invoice" aging={report.receivables} />
        </>
      )}
    </ReportPage>
  )
}

export function PurchasingReportPage() {
  const t = useT()
  return (
    <ReportPage
      titleKey="nav.report.purchasing"
      load={commands.purchasingReport}
    >
      {(report) => (
        <>
          <Totals totals={report.totals} />
          <GroupTable
            title={t("reports.bySupplier")}
            name={t("purchasing.supplier")}
            rows={report.suppliers}
          />
          <ReportSection title={t("reports.byItem")}>
            <ReportTable
              rows={report.items}
              rowKey={({ item }) => `${item.id}:${item.uom}`}
              columns={[
                {
                  label: t("reports.item"),
                  cell: ({ item }) => (
                    <Snapshot code={item.code} name={item.name} />
                  ),
                },
                { label: t("inventory.uom"), cell: ({ item }) => item.uom },
                {
                  label: t("reports.billedQuantity"),
                  numeric: true,
                  cell: (row) => formatQty(row.quantity, t),
                },
                {
                  label: t("reports.netAmount"),
                  numeric: true,
                  cell: (row) => rupiah(row.amountSen, t),
                },
              ]}
            />
          </ReportSection>
          <Documents kind="bill" rows={report.bills} />
          <Aging kind="bill" aging={report.payables} />
        </>
      )}
    </ReportPage>
  )
}

function Totals({ totals }: { totals: TradeReportTotals }) {
  const t = useT()
  return (
    <ReportSummary
      items={[
        { label: t("reports.documents"), value: t.count(totals.count) },
        ...amountFields.map(([key, label]) => ({
          label: t(label),
          value: rupiah(totals.amounts[key], t),
          emphasize: key === "totalSen",
        })),
      ]}
    />
  )
}

function amountColumns<TRow>(
  t: T,
  amounts: (row: TRow) => TradeReportAmounts
): Array<ReportColumn<TRow>> {
  return amountFields.map(([key, label]) => ({
    label: t(label),
    numeric: true,
    cell: (row) => rupiah(amounts(row)[key], t),
  }))
}

function GroupTable({
  title,
  name,
  rows,
}: {
  title: string
  name: string
  rows: Array<TradeReportGroup>
}) {
  const t = useT()
  return (
    <ReportSection title={title}>
      <ReportTable
        rows={rows}
        rowKey={(row) => row.id ?? "no-project"}
        columns={[
          {
            label: name,
            cell: (row) => (
              <Snapshot
                code={row.code}
                name={row.name ?? t("reports.noProject")}
              />
            ),
          },
          {
            label: t("reports.documents"),
            numeric: true,
            cell: (row) => t.count(row.totals.count),
          },
          ...amountColumns<TradeReportGroup>(t, (row) => row.totals.amounts),
        ]}
      />
    </ReportSection>
  )
}

function TradeLink({
  kind,
  id,
  number,
}: {
  kind: TradeKind
  id: string
  number: string
}) {
  const className = "font-mono font-medium underline underline-offset-4"
  return kind === "invoice" ? (
    <Link
      className={className}
      to="/invoices/$invoiceId"
      params={{ invoiceId: id }}
    >
      {number}
    </Link>
  ) : (
    <Link className={className} to="/bills/$id" params={{ id }}>
      {number}
    </Link>
  )
}

function Documents({
  kind,
  rows,
}: {
  kind: TradeKind
  rows: Array<TradeReportDocument>
}) {
  const t = useT()
  return (
    <ReportSection title={t(kind === "invoice" ? "nav.invoice" : "nav.bill")}>
      <ReportTable
        rows={rows}
        rowKey={(row) => row.id}
        columns={[
          {
            label: t("reports.number"),
            cell: (row) => <TradeLink kind={kind} {...row} />,
          },
          { label: t("finance.date"), cell: (row) => displayDate(row.date, t) },
          {
            label: t(
              kind === "invoice" ? "sales.customer" : "purchasing.supplier"
            ),
            cell: (row) => (
              <Snapshot code={row.partyCode} name={row.partyName} />
            ),
          },
          ...amountColumns<TradeReportDocument>(t, (row) => row.amounts),
        ]}
      />
    </ReportSection>
  )
}

function Aging({ kind, aging }: { kind: TradeKind; aging: TradeAgingReport }) {
  const t = useT()
  return (
    <ReportSection
      title={t(kind === "invoice" ? "reports.receivables" : "reports.payables")}
    >
      <p className="text-sm text-muted-foreground">
        {t("reports.currentStatusNote")}
      </p>
      <ReportSummary
        items={[
          ...ageFields.map(([key, label]) => ({
            label: t(label),
            value: rupiah(aging[key], t),
          })),
          {
            label: t("reports.outstanding"),
            value: rupiah(aging.totalSen, t),
            emphasize: true,
          },
        ]}
      />
      <ReportTable<TradeAgingDocument>
        rows={aging.documents}
        rowKey={(row) => row.id}
        empty={t(
          kind === "invoice" ? "reports.noReceivables" : "reports.noPayables"
        )}
        columns={[
          {
            label: t("reports.number"),
            cell: (row) => <TradeLink kind={kind} {...row} />,
          },
          {
            label: t(
              kind === "invoice" ? "sales.customer" : "purchasing.supplier"
            ),
            cell: (row) => (
              <Snapshot code={row.partyCode} name={row.partyName} />
            ),
          },
          {
            label: t("reports.dueDate"),
            cell: (row) => displayDate(row.dueDate, t),
          },
          {
            label: t("reports.daysPastDue"),
            numeric: true,
            cell: (row) => t.count(row.daysPastDue),
          },
          {
            label: t("reports.outstanding"),
            numeric: true,
            cell: (row) => rupiah(row.outstandingSen, t),
          },
        ]}
      />
    </ReportSection>
  )
}
