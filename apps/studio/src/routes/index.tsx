import { useState } from "react"
import { IconChartAreaLine } from "@tabler/icons-react"
import { useQuery } from "@tanstack/react-query"
import { Link, createFileRoute } from "@tanstack/react-router"
import {
  Alert,
  AlertAction,
  AlertDescription,
  AlertTitle,
} from "@kemxtri/ui/components/alert"
import { Button } from "@kemxtri/ui/components/button"
import { Card, CardContent, CardHeader, CardTitle } from "@kemxtri/ui/components/card"
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
} from "@kemxtri/ui/components/empty"
import { Skeleton } from "@kemxtri/ui/components/skeleton"
import { Spinner } from "@kemxtri/ui/components/spinner"

import { TableSkeleton } from "@/components/page-skeleton"
import { ExportActivityChart } from "@/features/dashboard/export-activity-chart"
import { dashboardQuery } from "@/features/dashboard/queries"
import {
  SectionCards,
  SectionCardsSkeleton,
} from "@/features/dashboard/section-cards"
import { wristbandsQuery } from "@/features/projects/queries"
import { TAB_LABEL_KEYS } from "@/features/projects/status"
import type { StatusTab } from "@/features/projects/status"
import { WristbandsTable } from "@/features/projects/wristbands-table"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { useT } from "@/lib/i18n"

export const Route = createFileRoute("/")({
  component: DashboardPage,
})

/**
 * Overview: headline numbers as a compact strip, then the wristband
 * work block (defaults to ready-to-export, with Generate), and the
 * export trend as supporting evidence below the work.
 */
function DashboardPage() {
  const overview = useQuery(dashboardQuery)
  const wristbands = useQuery(wristbandsQuery())
  const t = useT()
  const [tab, setTab] = useState<StatusTab>("ready_to_export")
  const readyCount =
    wristbands.data?.filter(
      (wristband) => wristband.status === "ready_to_export"
    ).length ?? 0
  const tabCount = !wristbands.data
    ? 0
    : tab === "all"
      ? wristbands.data.length
      : wristbands.data.filter((wristband) => wristband.status === tab).length
  // Each source contributes its own segment; a failed source drops out
  // instead of taking the whole summary with it.
  const summaryParts: Array<string> = []
  if (overview.isSuccess) {
    summaryParts.push(
      t("dashboard.summaryProjects", {
        count: t.count(overview.data.activeProjects),
      }),
      t("dashboard.summaryInProgress", {
        count: t.count(overview.data.wristbandsInProgress),
      })
    )
  }
  if (wristbands.isSuccess) {
    summaryParts.push(
      t("dashboard.summaryReady", { count: t.count(readyCount) })
    )
  }
  if (overview.isSuccess) {
    summaryParts.push(
      t("dashboard.summaryCodes", {
        count: t.count(overview.data.codesIssued),
      })
    )
  }

  return (
    <div className="flex flex-1 flex-col">
      <div className="@container/main flex flex-1 flex-col gap-2">
        <div className="flex flex-col gap-4 py-4 md:gap-6 md:py-6">
          <div className="px-4 lg:px-6">
            <h1 className="font-heading text-2xl font-semibold tracking-tight">
              {t("nav.dashboard")}
            </h1>
            {summaryParts.length > 0 ? (
              <p className="mt-1 text-sm text-muted-foreground">
                {summaryParts.join(" · ")}
              </p>
            ) : overview.isPending || wristbands.isPending ? (
              <Skeleton className="mt-2 h-4 w-72 max-w-full" />
            ) : null}
          </div>
          {overview.isPending ? (
            <SectionCardsSkeleton />
          ) : overview.isError ? (
            <div className="px-4 lg:px-6">
              <LoadErrorCard
                error={overview.error}
                retrying={overview.isFetching}
                onRetry={() => void overview.refetch()}
              />
            </div>
          ) : (
            <SectionCards overview={overview.data} />
          )}
          <section className="flex flex-col gap-2 px-4 lg:px-6">
            <h2 className="font-heading text-lg font-medium">
              {t(TAB_LABEL_KEYS[tab])} ({t.count(tabCount)})
            </h2>
            {wristbands.isPending ? (
              <TableSkeleton columns={9} rows={10} />
            ) : wristbands.isError ? (
              <LoadErrorCard
                error={wristbands.error}
                retrying={wristbands.isFetching}
                onRetry={() => void wristbands.refetch()}
              />
            ) : (
              <WristbandsTable
                rows={wristbands.data}
                showProject
                showGenerate
                defaultStatus="ready_to_export"
                onTabChange={setTab}
                emptyAction={
                  <Button
                    variant="outline"
                    size="sm"
                    render={<Link to="/projects" />}
                  >
                    {t("dashboard.emptyCta")}
                  </Button>
                }
              />
            )}
          </section>
          <div className="px-4 lg:px-6">
            {overview.isPending ? (
              <Skeleton className="h-[352px] w-full rounded-xl" />
            ) : overview.isSuccess ? (
              <ExportActivityChart data={overview.data.exportsPerDay} />
            ) : (
              <Card>
                <CardHeader>
                  <CardTitle>{t("dashboard.chart.title")}</CardTitle>
                </CardHeader>
                <CardContent>
                  <Empty className="h-[250px]">
                    <EmptyHeader>
                      <EmptyMedia variant="icon">
                        <IconChartAreaLine />
                      </EmptyMedia>
                      <EmptyDescription>
                        {t("dashboard.chart.unavailable")}
                      </EmptyDescription>
                    </EmptyHeader>
                  </Empty>
                </CardContent>
              </Card>
            )}
          </div>
        </div>
      </div>
    </div>
  )
}

/** A failed section as a proper alert: what happened, plus a way back. */
function LoadErrorCard({
  error,
  onRetry,
  retrying,
}: {
  error: unknown
  onRetry: () => void
  retrying: boolean
}) {
  const t = useT()
  return (
    <Alert variant="destructive">
      <AlertTitle>{t("common.somethingWrong")}</AlertTitle>
      <AlertDescription>{commandErrorMessage(error)}</AlertDescription>
      <AlertAction>
        <Button
          size="sm"
          variant="outline"
          onClick={onRetry}
          disabled={retrying}
        >
          {retrying && <Spinner data-icon="inline-start" />}
          {t("common.retry")}
        </Button>
      </AlertAction>
    </Alert>
  )
}
