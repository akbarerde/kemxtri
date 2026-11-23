import { useState } from "react"
import { Area, AreaChart, CartesianGrid, XAxis, YAxis } from "recharts"
import { IconChartAreaLine } from "@tabler/icons-react"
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
  ChartTooltip,
  ChartTooltipContent,
} from "@workspace/ui/components/chart"
import type { ChartConfig } from "@workspace/ui/components/chart"
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@workspace/ui/components/empty"
import {
  ToggleGroup,
  ToggleGroupItem,
} from "@workspace/ui/components/toggle-group"

import { fillDays, localIsoDate, parseIsoDate } from "./series"
import type { RangeDays } from "./series"
import type { DailyExports } from "@/lib/ipc/bindings"
import { formatQuantity } from "@/features/projects/quantity"

type Metric = "sheets" | "wristbands"

// One measure at a time: sheets and wristbands differ ~30× in scale, so
// sharing an axis (or stacking them) would flatten the sheets line.
const chartConfig = {
  sheets: { label: "Sheets", color: "var(--chart-3)" },
  wristbands: { label: "Wristbands", color: "var(--chart-3)" },
} satisfies ChartConfig

const RANGES: Array<{ days: RangeDays; label: string }> = [
  { days: 90, label: "Last 3 months" },
  { days: 30, label: "Last 30 days" },
  { days: 7, label: "Last 7 days" },
]

const shortDate = (iso: string) =>
  parseIsoDate(iso).toLocaleDateString("en-GB", {
    day: "numeric",
    month: "short",
  })

/** Sheets or wristbands exported per day. */
export function ExportActivityChart({
  data,
}: {
  data: ReadonlyArray<DailyExports>
}) {
  const [days, setDays] = useState<RangeDays>(30)
  const [metric, setMetric] = useState<Metric>("sheets")

  if (data.length === 0) {
    return (
      <Card>
        <CardHeader>
          <CardTitle>Export activity</CardTitle>
          <CardDescription>
            Sheets and wristbands exported per day
          </CardDescription>
        </CardHeader>
        <CardContent>
          <Empty className="h-[250px]">
            <EmptyHeader>
              <EmptyMedia variant="icon">
                <IconChartAreaLine />
              </EmptyMedia>
              <EmptyTitle>No exports yet</EmptyTitle>
              <EmptyDescription>
                Exported sheets will appear here.
              </EmptyDescription>
            </EmptyHeader>
          </Empty>
        </CardContent>
      </Card>
    )
  }

  const series = fillDays(data, days, localIsoDate(new Date()))
  const label = chartConfig[metric].label
  const range = RANGES.find((r) => r.days === days)?.label ?? ""

  return (
    <Card className="@container/card">
      <CardHeader>
        <CardTitle>{label} exported</CardTitle>
        <CardDescription>{range}, per day</CardDescription>
        <CardAction className="flex flex-wrap justify-end gap-2">
          <ToggleGroup
            aria-label="Measure"
            variant="outline"
            size="sm"
            value={[metric]}
            onValueChange={(next: Array<unknown>) => {
              if (next[0] === "sheets" || next[0] === "wristbands") {
                setMetric(next[0])
              }
            }}
          >
            <ToggleGroupItem value="sheets">Sheets</ToggleGroupItem>
            <ToggleGroupItem value="wristbands">Wristbands</ToggleGroupItem>
          </ToggleGroup>
          <ToggleGroup
            aria-label="Time range"
            variant="outline"
            size="sm"
            value={[String(days)]}
            onValueChange={(next: Array<unknown>) => {
              const value = Number(next[0])
              if (value === 7 || value === 30 || value === 90) setDays(value)
            }}
          >
            {RANGES.map((r) => (
              <ToggleGroupItem key={r.days} value={String(r.days)}>
                {r.label}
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
                  stopColor={`var(--color-${metric})`}
                  stopOpacity={0.6}
                />
                <stop
                  offset="95%"
                  stopColor={`var(--color-${metric})`}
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
              tickFormatter={(value: number) => formatQuantity(value)}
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
              dataKey={metric}
              type="monotone"
              fill="url(#fillExports)"
              stroke={`var(--color-${metric})`}
              strokeWidth={2}
            />
          </AreaChart>
        </ChartContainer>
        <table className="sr-only">
          <caption>
            {label} exported per day, {range.toLowerCase()}
          </caption>
          <tbody>
            {series
              .filter((day) => day[metric] > 0)
              .map((day) => (
                <tr key={day.date}>
                  <th scope="row">{day.date}</th>
                  <td>{day[metric]}</td>
                </tr>
              ))}
          </tbody>
        </table>
      </CardContent>
    </Card>
  )
}
