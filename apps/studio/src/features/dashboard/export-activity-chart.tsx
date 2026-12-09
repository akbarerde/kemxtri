import { useMemo, useState } from "react"
import { Area, AreaChart, CartesianGrid, XAxis, YAxis } from "recharts"
import { IconChartAreaLine } from "@tabler/icons-react"
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@kemxtri/ui/components/card"
import {
  ChartContainer,
  ChartTooltip,
  ChartTooltipContent,
} from "@kemxtri/ui/components/chart"
import type { ChartConfig } from "@kemxtri/ui/components/chart"
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@kemxtri/ui/components/empty"
import {
  ToggleGroup,
  ToggleGroupItem,
} from "@kemxtri/ui/components/toggle-group"

import { fillDays, localIsoDate, parseIsoDate } from "./series"
import type { RangeDays } from "./series"
import type { DailyExports } from "@/lib/ipc/bindings"
import { useT } from "@/lib/i18n"
import type { MessageKey } from "@/lib/i18n"

const RANGES: Array<{ days: RangeDays; labelKey: MessageKey }> = [
  { days: 90, labelKey: "dashboard.chart.last90" },
  { days: 30, labelKey: "dashboard.chart.last30" },
  { days: 7, labelKey: "dashboard.chart.last7" },
]

/** Wristbands exported per day. */
export function ExportActivityChart({
  data,
}: {
  data: ReadonlyArray<DailyExports>
}) {
  const [days, setDays] = useState<RangeDays>(30)
  const t = useT()
  const chartConfig = useMemo(
    () =>
      ({
        wristbands: { label: t("dashboard.wristbands"), color: "var(--chart-3)" },
      }) satisfies ChartConfig,
    [t]
  )
  const shortDate = (iso: string) => t.dayMonth(parseIsoDate(iso))

  if (data.length === 0) {
    return (
      <Card>
        <CardHeader>
          <CardTitle>{t("dashboard.chart.title")}</CardTitle>
          <CardDescription>{t("dashboard.chart.description")}</CardDescription>
        </CardHeader>
        <CardContent>
          <Empty className="h-[250px]">
            <EmptyHeader>
              <EmptyMedia variant="icon">
                <IconChartAreaLine />
              </EmptyMedia>
              <EmptyTitle>{t("dashboard.chart.emptyTitle")}</EmptyTitle>
              <EmptyDescription>
                {t("dashboard.chart.emptyDescription")}
              </EmptyDescription>
            </EmptyHeader>
          </Empty>
        </CardContent>
      </Card>
    )
  }

  const series = fillDays(data, days, localIsoDate(new Date()))
  const rangeKey = RANGES.find((r) => r.days === days)?.labelKey
  const range = rangeKey ? t(rangeKey) : ""

  return (
    <Card className="@container/card">
      <CardHeader>
        <CardTitle>{t("dashboard.chart.title")}</CardTitle>
        <CardDescription>
          {t("dashboard.chart.perDay", { range })}
        </CardDescription>
        <CardAction className="flex flex-wrap justify-end gap-2">
          <ToggleGroup
            aria-label={t("dashboard.chart.timeRange")}
            variant="outline"
            size="sm"
            spacing={0}
            value={[String(days)]}
            onValueChange={(next: Array<unknown>) => {
              const value = Number(next[0])
              if (value === 7 || value === 30 || value === 90) setDays(value)
            }}
          >
            {RANGES.map((r) => (
              <ToggleGroupItem key={r.days} value={String(r.days)}>
                {t(r.labelKey)}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
        </CardAction>
      </CardHeader>
      <CardContent className="px-2 pt-4 sm:px-6 sm:pt-6">
        <ChartContainer
          config={chartConfig}
          className="aspect-auto h-[250px] w-full"
        >
          <AreaChart data={series}>
            <defs>
              <linearGradient id="fillExports" x1="0" y1="0" x2="0" y2="1">
                <stop
                  offset="5%"
                  stopColor="var(--color-wristbands)"
                  stopOpacity={0.6}
                />
                <stop
                  offset="95%"
                  stopColor="var(--color-wristbands)"
                  stopOpacity={0.05}
                />
              </linearGradient>
            </defs>
            <CartesianGrid vertical={false} />
            <XAxis
              dataKey="date"
              tickLine={false}
              axisLine={false}
              tickMargin={8}
              minTickGap={32}
              tickFormatter={shortDate}
            />
            <YAxis
              allowDecimals={false}
              tickLine={false}
              axisLine={false}
              width={40}
              tickFormatter={(value: number) => t.count(value)}
            />
            <ChartTooltip
              cursor={{ strokeDasharray: "3 3" }}
              content={
                <ChartTooltipContent
                  labelFormatter={(value) => shortDate(String(value))}
                  indicator="line"
                />
              }
            />
            <Area
              dataKey="wristbands"
              type="monotone"
              fill="url(#fillExports)"
              stroke="var(--color-wristbands)"
              strokeWidth={2}
            />
          </AreaChart>
        </ChartContainer>
        <table className="sr-only">
          <caption>
            {t("dashboard.chart.caption", { range: range.toLowerCase() })}
          </caption>
          <tbody>
            {series
              .filter((day) => day.wristbands > 0)
              .map((day) => (
                <tr key={day.date}>
                  <th scope="row">{day.date}</th>
                  <td>{day.wristbands}</td>
                </tr>
              ))}
          </tbody>
        </table>
      </CardContent>
    </Card>
  )
}
