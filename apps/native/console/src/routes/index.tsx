import { useQuery } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"
import { Skeleton } from "@workspace/ui/components/skeleton"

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

/** Overview: headline numbers, export activity and every wristband. */
function DashboardPage() {
  const overview = useQuery(dashboardQuery)
  const wristbands = useQuery(wristbandsQuery())
  const t = useT()

  return (
    <div className="flex flex-1 flex-col">
      <div className="@container/main flex flex-1 flex-col gap-2">
        <div className="flex flex-col gap-4 py-4 md:gap-6 md:py-6">
          {overview.isPending ? (
            <SectionCardsSkeleton />
          ) : overview.isError ? (
            <LoadError error={overview.error} />
          ) : (
            <SectionCards overview={overview.data} />
          )}
          <div className="px-4 lg:px-6">
            {overview.isPending ? (
              <Skeleton className="h-[352px] w-full rounded-xl" />
            ) : overview.isSuccess ? (
              <ExportActivityChart data={overview.data.exportsPerDay} />
            ) : null}
          </div>
          <section className="flex flex-col gap-4 px-4 lg:px-6">
            <h2 className="font-heading text-lg font-medium">
              {t("dashboard.wristbands")}
            </h2>
            {wristbands.isPending ? (
              <TableSkeleton columns={7} />
            ) : wristbands.isError ? (
              <LoadError error={wristbands.error} />
            ) : (
              <WristbandsTable rows={wristbands.data} showProject />
            )}
          </section>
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
