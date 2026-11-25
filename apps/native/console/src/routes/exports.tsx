import { useSuspenseQuery } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"
import { IconHistory } from "@tabler/icons-react"
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@workspace/ui/components/empty"

import { ExportHistoryTable } from "@/features/history/export-history-table"
import { exportHistoryQuery } from "@/features/history/queries"

export const Route = createFileRoute("/exports")({
  loader: ({ context }) =>
    context.queryClient.ensureQueryData(exportHistoryQuery),
  component: ExportHistoryPage,
})

function ExportHistoryPage() {
  const { data: runs } = useSuspenseQuery(exportHistoryQuery)

  return (
    <div className="flex flex-1 flex-col gap-6 p-4 lg:p-6">
      <div className="flex flex-col gap-1">
        <h1 className="font-heading text-2xl font-semibold tracking-tight">
          Export History
        </h1>
        <p className="text-sm text-muted-foreground">
          Every Generate run on this PC, newest first: what was printed, and
          when.
        </p>
      </div>
      {runs.length > 0 ? (
        <ExportHistoryTable rows={runs} />
      ) : (
        <Empty className="border">
          <EmptyHeader>
            <EmptyMedia variant="icon">
              <IconHistory />
            </EmptyMedia>
            <EmptyTitle>No exports yet</EmptyTitle>
            <EmptyDescription>
              Generate a wristband to see it here.
            </EmptyDescription>
          </EmptyHeader>
        </Empty>
      )}
    </div>
  )
}
