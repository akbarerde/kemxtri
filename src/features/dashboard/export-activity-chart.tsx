import { useMemo, useState } from "react"
import { Area, AreaChart, CartesianGrid, XAxis } from "recharts"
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
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@kemxtri/ui/components/select"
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
        wristbands: {
          label: t("dashboard.wristbands"),
          color: "var(--chart-1)",
        },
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
  const total = series.reduce((sum, day) => sum + day.wristbands, 0)
  const peak = series.reduce((max, day) => Math.max(max, day.wristbands), 0)
  const peakDay = series.find((day) => day.wristbands === peak)?.date ?? ""
  const rangeKey = RANGES.find((r) => r.days === days)?.labelKey
  const range = rangeKey ? t(rangeKey) : ""

  return (
    <Card className="@container/card">
      <CardHeader>
        <CardTitle>{t("dashboard.chart.title")}</CardTitle>
        <CardDescription>
          {t("dashboard.chart.perDay", { range })}
          {total > 0 &&
            ` · ${t("dashboard.chart.total", {
              total: t.count(total),
              peak: t.count(peak),
              day: shortDate(peakDay),
            })}`}
        </CardDescription>
        <CardAction className="flex flex-wrap justify-end gap-2">
          <ToggleGroup
            aria-label={t("dashboard.chart.timeRange")}
            variant="outline"
            spacing={0}
            value={[String(days)]}
            onValueChange={(next: Array<unknown>) => {
              const value = Number(next[0])
              if (value === 7 || value === 30 || value === 90) setDays(value)
            }}
            className="hidden *:data-[slot=toggle-group-item]:px-4! @[767px]/card:flex"
          >
            {RANGES.map((r) => (
              <ToggleGroupItem key={r.days} value={String(r.days)}>
                {t(r.labelKey)}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
          <Select
            value={String(days)}
            onValueChange={(next: string | null) => {
              const value = Number(next)
              if (value === 7 || value === 30 || value === 90) setDays(value)
            }}
          >
            <SelectTrigger
              className="flex w-40 **:data-[slot=select-value]:block **:data-[slot=select-value]:truncate @[767px]/card:hidden"
              size="sm"
              aria-label={t("dashboard.chart.timeRange")}
            >
              <SelectValue />
            </SelectTrigger>
            <SelectContent align="end">
              {RANGES.map((r) => (
                <SelectItem key={r.days} value={String(r.days)}>
                  {t(r.labelKey)}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </CardAction>
      </CardHeader>
      <CardContent className="px-2 pt-4 sm:px-6 sm:pt-6">
        <ChartContainer
          config={chartConfig}
          className="aspect-auto h-[250px] w-full"
        >
          <AreaChart data={series}>
            <defs>
              <linearGradient id="fillWristbands" x1="0" y1="0" x2="0" y2="1">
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
            <ChartTooltip
              cursor={false}
              content={
                <ChartTooltipContent
                  labelFormatter={(value) => shortDate(String(value))}
                  indicator="dot"
                />
              }
            />
            <Area
              dataKey="wristbands"
              type="natural"
              fill="url(#fillWristbands)"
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
                  <th scope="row">{shortDate(day.date)}</th>
                  <td>{day.wristbands}</td>
                </tr>
              ))}
          </tbody>
        </table>
      </CardContent>
    </Card>
  )
}
