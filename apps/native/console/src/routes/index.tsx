import { useQuery } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"
import { Skeleton } from "@workspace/ui/components/skeleton"

import { ExportActivityChart } from "@/features/dashboard/export-activity-chart"
import { dashboardQuery } from "@/features/dashboard/queries"
import {
  SectionCards,
  SectionCardsSkeleton,
} from "@/features/dashboard/section-cards"
import { wristbandsQuery } from "@/features/projects/queries"
import { WristbandsTable } from "@/features/projects/wristbands-table"
import { commandErrorMessage } from "@/lib/ipc/errors"

export const Route = createFileRoute("/")({
  loader: () => ({ crumb: "Dashboard" }),
  component: DashboardPage,
})

/** Overview: headline numbers, export activity and every wristband. */
function DashboardPage() {
  const overview = useQuery(dashboardQuery)
  const wristbands = useQuery(wristbandsQuery())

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
            <h2 className="font-heading text-lg font-medium">Wristbands</h2>
            {wristbands.isPending ? (
              <Skeleton className="h-48 w-full rounded-lg" />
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
  return (
    <p className="px-4 text-sm text-destructive lg:px-6" role="alert">
      {commandErrorMessage(error)}
    </p>
  )
}
