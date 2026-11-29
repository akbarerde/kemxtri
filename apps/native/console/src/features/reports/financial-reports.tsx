import type { ReactNode } from "react"
import { Badge } from "@workspace/ui/components/badge"

import { rupiah } from "@/features/finance/format"
import { useT } from "@/lib/i18n"
import { commands } from "@/lib/ipc/bindings"
import type {
  BalanceSheetReportDto_Serialize as BalanceSheetReportDto,
  FinancialReportSection_Serialize as FinancialReportSection,
  ProfitLossReportDto_Serialize as ProfitLossReportDto,
} from "@/lib/ipc/bindings"
import { ReportPage } from "./report-page"
import {
  ReportSection,
  ReportSummary,
  ReportTable,
  Snapshot,
} from "./report-ui"

export function ProfitLossPage() {
  return (
    <ReportPage
      titleKey="nav.report.profitLoss"
      load={(from, to) => commands.profitLossReport(from, to)}
    >
      {(report) => <ProfitLossBody report={report} />}
    </ReportPage>
  )
}

function ProfitLossBody({ report }: { report: ProfitLossReportDto }) {
  const t = useT()
  const empty = t("reports.noAccountActivity")
  return (
    <>
      <ReportSummary
        items={[
          {
            label: t("reports.revenue"),
            value: rupiah(report.revenue.totalSen, t),
          },
          {
            label: t("reports.costOfGoods"),
            value: rupiah(report.costOfGoods.totalSen, t),
          },
          {
            label: t("reports.grossProfit"),
            value: rupiah(report.grossProfitSen, t),
          },
          {
            label: t("nav.expense"),
            value: rupiah(report.expenses.totalSen, t),
          },
          {
            label: t("reports.netProfit"),
            value: rupiah(report.netProfitSen, t),
            emphasize: true,
          },
        ]}
      />
      <Accounts
        title={t("reports.revenue")}
        section={report.revenue}
        empty={empty}
      />
      <Accounts
        title={t("reports.costOfGoods")}
        section={report.costOfGoods}
        empty={empty}
      />
      <Accounts
        title={t("nav.expense")}
        section={report.expenses}
        empty={empty}
      />
    </>
  )
}

export function BalanceSheetPage() {
  return (
    <ReportPage
      titleKey="nav.report.balanceSheet"
      asOf
      load={(_from, to) => commands.balanceSheetReport(to)}
    >
      {(report) => <BalanceSheetBody report={report} />}
    </ReportPage>
  )
}

function BalanceSheetBody({ report }: { report: BalanceSheetReportDto }) {
  const t = useT()
  const empty = t("reports.noBalances")
  const equity = {
    ...report.equity,
    accounts: [
      ...report.equity.accounts,
      {
        id: "current-profit",
        code: "",
        name: t("reports.currentYearProfit"),
        role: null,
        balanceSen: report.currentYearProfitSen,
      },
    ],
  }
  return (
    <>
      <ReportSection
        title={t("reports.balanceEquation")}
        total={
          <Badge variant={report.balanced ? "secondary" : "destructive"}>
            {report.balanced
              ? t("reports.balanced")
              : t("reports.unbalanced", {
                  amount: rupiah(report.differenceSen, t),
                })}
          </Badge>
        }
      >
        <ReportSummary
          items={[
            {
              label: t("reports.totalAssets"),
              value: rupiah(report.totalAssetsSen, t),
              emphasize: true,
            },
            {
              label: t("reports.totalLiabilitiesEquity"),
              value: rupiah(report.totalLiabilitiesEquitySen, t),
              emphasize: true,
            },
          ]}
        />
      </ReportSection>
      <Accounts
        title={t("reports.assets")}
        section={report.assets}
        empty={empty}
      />
      <Accounts
        title={t("reports.liabilities")}
        section={report.liabilities}
        empty={empty}
      />
      <Accounts title={t("reports.equity")} section={equity} empty={empty}>
        <p className="text-sm text-muted-foreground">
          {t("reports.priorYearsProfit", {
            amount: rupiah(report.priorYearsProfitSen, t),
          })}
        </p>
      </Accounts>
    </>
  )
}

function Accounts({
  title,
  section,
  empty,
  children,
}: {
  title: string
  section: FinancialReportSection
  empty: string
  children?: ReactNode
}) {
  const t = useT()
  return (
    <ReportSection title={title} total={rupiah(section.totalSen, t)}>
      <ReportTable
        rows={section.accounts}
        rowKey={(row) => row.id}
        empty={empty}
        columns={[
          {
            label: t("reports.account"),
            cell: (row) => <Snapshot code={row.code} name={row.name} />,
          },
          {
            label: t("finance.balance"),
            numeric: true,
            cell: (row) => rupiah(row.balanceSen, t),
          },
        ]}
      />
      {children}
    </ReportSection>
  )
}
