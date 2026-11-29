import { useMemo } from "react"
import type { ReactNode } from "react"
import { useQuery } from "@tanstack/react-query"
import { Link } from "@tanstack/react-router"
import { Bar, BarChart, CartesianGrid, XAxis, YAxis } from "recharts"
import { IconAlertTriangle } from "@tabler/icons-react"
import {
  Alert,
  AlertAction,
  AlertDescription,
} from "@workspace/ui/components/alert"
import { Button } from "@workspace/ui/components/button"
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@workspace/ui/components/card"
import {
  ChartContainer,
  ChartLegend,
  ChartLegendContent,
  ChartTooltip,
  ChartTooltipContent,
} from "@workspace/ui/components/chart"
import type { ChartConfig } from "@workspace/ui/components/chart"
import { Skeleton } from "@workspace/ui/components/skeleton"

import { StatCards, StatCardsSkeleton } from "@/components/stat-cards"
import {
  displayDate,
  localOffset,
  rupiah,
  today,
} from "@/features/finance/format"
import { FinancePage, QueryFailure } from "@/features/finance/ui"
import { formatQty, stockStatus } from "@/features/inventory/format"
import { useT } from "@/lib/i18n"
import type { T } from "@/lib/i18n"
import { commands } from "@/lib/ipc/bindings"
import type { TradeAgingDocument } from "@/lib/ipc/bindings"

const MONTHS = 6
const LIST_SIZE = 5

const pad = (n: number) => String(n).padStart(2, "0")
const isoDate = (d: Date) =>
  `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`

/** This month, up to today. */
function thisMonth() {
  const to = today()
  return { from: `${to.slice(0, 7)}-01`, to }
}

/** The last `MONTHS` calendar months, oldest first; the current one ends today. */
function lastMonths() {
  const now = new Date()
  return Array.from({ length: MONTHS }, (_, index) => {
    const offset = MONTHS - 1 - index
    const first = new Date(now.getFullYear(), now.getMonth() - offset, 1)
    const last =
      offset === 0
        ? now
        : new Date(now.getFullYear(), now.getMonth() - offset + 1, 0)
    return { month: first, from: isoDate(first), to: isoDate(last) }
  })
}

const sen = (value: string) => BigInt(value)
const rupiahNumber = (value: string | bigint) => Number(BigInt(value)) / 100
const locale = (t: T) => (t.language === "id" ? "id-ID" : "en-US")

const queryOptions = { networkMode: "always", staleTime: 0 } as const

/**
 * The ERP at a glance: this month's sales and profit, money on hand, what
 * customers owe and what is owed to suppliers, stock, a six-month trend
 * from the books, and the lists that need attention. Built from the
 * report commands, so every number matches its report.
 */
export function ErpDashboardPage() {
  const t = useT()
  const month = thisMonth()
  const offset = localOffset()

  const sales = useQuery({
    queryKey: ["erp-dashboard", "sales", month.from, month.to, offset],
    queryFn: () => commands.salesReport(month.from, month.to, offset),
    ...queryOptions,
  })
  const purchasing = useQuery({
    queryKey: ["erp-dashboard", "purchasing", month.from, month.to, offset],
    queryFn: () => commands.purchasingReport(month.from, month.to, offset),
    ...queryOptions,
  })
  const stock = useQuery({
    queryKey: ["erp-dashboard", "stock", month.from, month.to, offset],
    queryFn: () => commands.stockReport(month.from, month.to, offset),
    ...queryOptions,
  })
  const profit = useQuery({
    queryKey: ["erp-dashboard", "profit", month.from, month.to],
    queryFn: () => commands.profitLossReport(month.from, month.to),
    ...queryOptions,
  })
  const cash = useQuery({
    queryKey: ["erp-dashboard", "cash"],
    queryFn: () => commands.listFinanceCashBankAccounts(),
    ...queryOptions,
  })

  const monthName = new Date().toLocaleDateString(locale(t), {
    month: "long",
    year: "numeric",
  })
  const failed = [sales, purchasing, stock, profit, cash].find(
    (query) => query.isError
  )

  return (
    <FinancePage
      title={t("erpDashboard.title")}
      subtitle={t("erpDashboard.subtitle", { month: monthName })}
    >
      <div className="@container/main flex min-w-0 flex-col gap-6">
        {failed ? (
          <QueryFailure
            error={failed.error}
            retry={() => void failed.refetch()}
          />
        ) : sales.data &&
          purchasing.data &&
          stock.data &&
          profit.data &&
          cash.data ? (
          <>
            {stock.data.differenceSen !== "0" && (
              <Alert>
                <IconAlertTriangle />
                <AlertDescription>
                  {t("erpDashboard.booksDifference", {
                    amount: rupiah(stock.data.differenceSen, t),
                  })}
                </AlertDescription>
                <AlertAction>
                  <Button
                    size="sm"
                    variant="outline"
                    render={<Link to="/reports/stock" />}
                  >
                    {t("erpDashboard.openStockReport")}
                  </Button>
                </AlertAction>
              </Alert>
            )}
            <StatCards
              cards={[
                {
                  title: t("erpDashboard.sales"),
                  value: rupiah(sales.data.totals.amounts.totalSen, t),
                  footer: t("erpDashboard.salesNote", {
                    count: t.count(sales.data.totals.count),
                  }),
                },
                {
                  title: t("erpDashboard.profit"),
                  value: rupiah(profit.data.netProfitSen, t),
                  footer: t("erpDashboard.profitNote", {
                    amount: rupiah(profit.data.grossProfitSen, t),
                  }),
                },
                cashCard(cash.data, t),
                agingCard(
                  t("erpDashboard.receivables"),
                  sales.data.receivables,
                  t
                ),
                agingCard(
                  t("erpDashboard.payables"),
                  purchasing.data.payables,
                  t
                ),
                {
                  title: t("erpDashboard.stock"),
                  value: rupiah(stock.data.stockValueSen, t),
                  footer: t("erpDashboard.stockNote", {
                    low: t.count(
                      stock.data.items.filter(
                        (item) => stockStatus(item) === "low"
                      ).length
                    ),
                    out: t.count(
                      stock.data.items.filter(
                        (item) => stockStatus(item) === "out"
                      ).length
                    ),
                  }),
                },
              ]}
            />
            <TrendChart />
            <div className="grid grid-cols-1 gap-4 @3xl/main:grid-cols-2 @6xl/main:grid-cols-3">
              <ListCard
                title={t("erpDashboard.overdueInvoices")}
                report="/reports/sales"
                empty={t("erpDashboard.noOverdueInvoices")}
              >
                {sales.data.receivables.documents
                  .filter((doc) => doc.daysPastDue > 0)
                  .sort((a, b) => b.daysPastDue - a.daysPastDue)
                  .slice(0, LIST_SIZE)
                  .map((doc) => (
                    <DocumentRow key={doc.id} doc={doc} kind="invoice" />
                  ))}
              </ListCard>
              <ListCard
                title={t("erpDashboard.billsToPay")}
                report="/reports/purchasing"
                empty={t("erpDashboard.noBills")}
              >
                {[...purchasing.data.payables.documents]
                  .sort((a, b) => a.dueDate.localeCompare(b.dueDate))
                  .slice(0, LIST_SIZE)
                  .map((doc) => (
                    <DocumentRow key={doc.id} doc={doc} kind="bill" />
                  ))}
              </ListCard>
              <ListCard
                title={t("erpDashboard.lowStock")}
                report="/reports/stock"
                empty={t("erpDashboard.noLowStock")}
              >
                {stock.data.items
                  .filter((item) => stockStatus(item) !== "in")
                  .sort((a, b) => (a.available ?? 0) - (b.available ?? 0))
                  .slice(0, LIST_SIZE)
                  .map((item) => (
                    <ListRow
                      key={item.id}
                      primary={
                        <Link
                          to="/inventory"
                          className="font-medium underline-offset-4 hover:underline"
                        >
                          {item.name}
                        </Link>
                      }
                      secondary={`${item.code} · ${item.category}`}
                      value={t("erpDashboard.available", {
                        qty: `${formatQty(item.available, t)} ${item.uom}`,
                      })}
                      alert={stockStatus(item) === "out"}
                    />
                  ))}
              </ListCard>
            </div>
          </>
        ) : (
          <>
            <StatCardsSkeleton count={6} />
            <Skeleton className="h-[352px] w-full rounded-xl" />
          </>
        )}
      </div>
    </FinancePage>
  )
}

function cashCard(
  rows: Awaited<ReturnType<typeof commands.listFinanceCashBankAccounts>>,
  t: T
) {
  // Parents (1-1200 Bank once bank accounts exist) hold nothing themselves.
  const accounts = rows.filter(({ account }) => !account.hasChildren)
  const total = accounts.reduce(
    (sum, { account }) => sum + sen(account.balanceSen),
    0n
  )
  return {
    title: t("erpDashboard.cash"),
    value: rupiah(total, t),
    footer: t("erpDashboard.cashNote", { count: t.count(accounts.length) }),
  }
}

function agingCard(
  title: string,
  aging: { notDue: string; totalSen: string },
  t: T
) {
  const overdue = sen(aging.totalSen) - sen(aging.notDue)
  return {
    title,
    value: rupiah(aging.totalSen, t),
    footer:
      overdue > 0n
        ? t("erpDashboard.overdue", { amount: rupiah(overdue, t) })
        : t("erpDashboard.nothingOverdue"),
  }
}

/** Revenue and costs (cost of goods + expenses) per month, from the books. */
function TrendChart() {
  const t = useT()
  const months = lastMonths()
  const trend = useQuery({
    queryKey: ["erp-dashboard", "trend", months[0].from, months.at(-1)?.to],
    queryFn: () =>
      Promise.all(
        months.map(async ({ month, from, to }) => {
          const report = await commands.profitLossReport(from, to)
          return {
            month: isoDate(month),
            revenue: rupiahNumber(report.revenue.totalSen),
            costs: rupiahNumber(
              sen(report.costOfGoods.totalSen) + sen(report.expenses.totalSen)
            ),
            net: rupiahNumber(report.netProfitSen),
          }
        })
      ),
    ...queryOptions,
  })
  const config = useMemo(
    () =>
      ({
        revenue: {
          label: t("erpDashboard.revenue"),
          color: "var(--chart-2)",
        },
        costs: { label: t("erpDashboard.costs"), color: "var(--chart-5)" },
      }) satisfies ChartConfig,
    [t]
  )
  const monthLabel = (iso: string) =>
    new Date(`${iso}T00:00:00`).toLocaleDateString(locale(t), {
      month: "short",
    })
  const compact = new Intl.NumberFormat(locale(t), { notation: "compact" })
  const money = (value: number) => rupiah(BigInt(Math.round(value * 100)), t)

  return (
    <Card className="@container/card">
      <CardHeader>
        <CardTitle>{t("erpDashboard.trend")}</CardTitle>
        <CardDescription>{t("erpDashboard.trendNote")}</CardDescription>
      </CardHeader>
      <CardContent className="px-2 pt-2 sm:px-6">
        {trend.isError ? (
          <QueryFailure
            error={trend.error}
            retry={() => void trend.refetch()}
          />
        ) : !trend.data ? (
          <Skeleton className="h-[250px] w-full" />
        ) : (
          <>
            <ChartContainer
              config={config}
              className="aspect-auto h-[250px] w-full"
            >
              <BarChart data={trend.data}>
                <CartesianGrid vertical={false} />
                <XAxis
                  dataKey="month"
                  tickLine={false}
                  axisLine={false}
                  tickMargin={8}
                  tickFormatter={monthLabel}
                />
                <YAxis
                  tickLine={false}
                  axisLine={false}
                  width={48}
                  tickFormatter={(value: number) => compact.format(value)}
                />
                <ChartTooltip
                  content={
                    <ChartTooltipContent
                      labelFormatter={(value) => monthLabel(String(value))}
                      formatter={(value, name) => (
                        <div className="flex w-full justify-between gap-4">
                          <span className="text-muted-foreground">
                            {config[name as keyof typeof config].label}
                          </span>
                          <span className="font-mono tabular-nums">
                            {money(Number(value))}
                          </span>
                        </div>
                      )}
                    />
                  }
                />
                <ChartLegend content={<ChartLegendContent />} />
                <Bar dataKey="revenue" fill="var(--color-revenue)" radius={4} />
                <Bar dataKey="costs" fill="var(--color-costs)" radius={4} />
              </BarChart>
            </ChartContainer>
            <table className="sr-only">
              <caption>{t("erpDashboard.trend")}</caption>
              <tbody>
                {trend.data.map((row) => (
                  <tr key={row.month}>
                    <th scope="row">{monthLabel(row.month)}</th>
                    <td>{money(row.revenue)}</td>
                    <td>{money(row.costs)}</td>
                    <td>{money(row.net)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </>
        )}
      </CardContent>
    </Card>
  )
}

function ListCard({
  title,
  report,
  empty,
  children,
}: {
  title: string
  report: "/reports/sales" | "/reports/purchasing" | "/reports/stock"
  empty: string
  children: Array<ReactNode>
}) {
  const t = useT()
  return (
    <Card>
      <CardHeader>
        <CardTitle>{title}</CardTitle>
        <CardAction>
          <Link
            to={report}
            className="text-sm text-muted-foreground underline-offset-4 hover:underline"
          >
            {t("erpDashboard.viewReport")}
          </Link>
        </CardAction>
      </CardHeader>
      <CardContent>
        {children.length === 0 ? (
          <p className="text-sm text-muted-foreground">{empty}</p>
        ) : (
          <ul className="flex flex-col divide-y">{children}</ul>
        )}
      </CardContent>
    </Card>
  )
}

function ListRow({
  primary,
  secondary,
  value,
  note,
  alert = false,
}: {
  primary: ReactNode
  secondary: string
  value: string
  note?: string
  alert?: boolean
}) {
  return (
    <li className="flex items-start justify-between gap-3 py-2 text-sm first:pt-0 last:pb-0">
      <div className="flex min-w-0 flex-col">
        {primary}
        <span className="truncate text-muted-foreground">{secondary}</span>
      </div>
      <div className="flex shrink-0 flex-col items-end">
        <span className="tabular-nums">{value}</span>
        {note && (
          <span
            className={alert ? "text-destructive" : "text-muted-foreground"}
          >
            {note}
          </span>
        )}
      </div>
    </li>
  )
}

function DocumentRow({
  doc,
  kind,
}: {
  doc: TradeAgingDocument
  kind: "invoice" | "bill"
}) {
  const t = useT()
  const overdue = doc.daysPastDue > 0
  const link =
    kind === "invoice" ? (
      <Link
        to="/invoices/$invoiceId"
        params={{ invoiceId: doc.id }}
        className="font-mono font-medium underline-offset-4 hover:underline"
      >
        {doc.number}
      </Link>
    ) : (
      <Link
        to="/bills/$id"
        params={{ id: doc.id }}
        className="font-mono font-medium underline-offset-4 hover:underline"
      >
        {doc.number}
      </Link>
    )
  return (
    <ListRow
      primary={link}
      secondary={doc.partyName}
      value={rupiah(doc.outstandingSen, t)}
      note={
        overdue
          ? t("erpDashboard.daysOverdue", { days: t.count(doc.daysPastDue) })
          : t("erpDashboard.dueOn", { date: displayDate(doc.dueDate, t) })
      }
      alert={overdue}
    />
  )
}
