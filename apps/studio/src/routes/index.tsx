import { useQuery } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"
import { Skeleton } from "@kemxtri/ui/components/skeleton"

import { TableSkeleton } from "@/components/page-skeleton"
import { ExportActivityChart } from "@/features/dashboard/export-activity-chart"
import { dashboardQuery } from "@/features/dashboard/queries"
import {
  SectionCards,
  SectionCardsSkeleton,
} from "@/features/dashboard/section-cards"
import { wristbandsQuery } from "@/features/projects/queries"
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

  return (
    <div className="flex flex-1 flex-col">
      <div className="@container/main flex flex-1 flex-col gap-2">
        <div className="flex flex-col gap-4 py-4 md:gap-6 md:py-6">
          <div className="px-4 lg:px-6">
            <h1 className="font-heading text-2xl font-semibold tracking-tight">
              {t("nav.dashboard")}
            </h1>
            {overview.isSuccess && wristbands.isSuccess ? (
              <p className="mt-1 text-sm text-muted-foreground">
                {t("dashboard.stateSummary", {
                  projects: t.count(overview.data.activeProjects),
                  inProgress: t.count(overview.data.wristbandsInProgress),
                  ready: t.count(
                    wristbands.data.filter(
                      (wristband) => wristband.status === "ready_to_export"
                    ).length
                  ),
                })}
              </p>
            ) : overview.isPending ? (
              <Skeleton className="mt-2 h-4 w-72 max-w-full" />
            ) : null}
          </div>
          {overview.isPending ? (
            <SectionCardsSkeleton />
          ) : overview.isError ? (
            <LoadError error={overview.error} />
          ) : (
            <SectionCards overview={overview.data} />
          )}
          <section className="flex flex-col gap-2 px-4 lg:px-6">
            <h2 className="font-heading text-lg font-medium">
              {t("dashboard.projects")}
            </h2>
            {wristbands.isPending ? (
              <TableSkeleton columns={9} rows={10} />
            ) : wristbands.isError ? (
              <LoadError error={wristbands.error} />
            ) : (
              <WristbandsTable
                rows={wristbands.data}
                showProject
                showGenerate
                defaultStatus="ready_to_export"
              />
            )}
          </section>
          <div className="px-4 lg:px-6">
            {overview.isPending ? (
              <Skeleton className="h-[352px] w-full rounded-xl" />
            ) : overview.isSuccess ? (
              <ExportActivityChart data={overview.data.exportsPerDay} />
            ) : null}
          </div>
        </div>
      </div>
    </div>
  )
}

function LoadError({ error }: { error: unknown }) {
  // Re-renders the message when the language changes.
  useT()
  return (
    <p className="px-4 text-sm text-destructive lg:px-6" role="alert">
      {commandErrorMessage(error)}
    </p>
  )
}
