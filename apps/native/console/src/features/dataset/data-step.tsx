import { useSuspenseQuery } from "@tanstack/react-query"
import { Link } from "@tanstack/react-router"
import { IconListNumbers } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@workspace/ui/components/empty"

import { CodeList } from "./code-list"
import { LockBanner } from "./lock-banner"
import { NumberFormatCard } from "./number-format-card"
import { QrCodesCard } from "./qr-codes-card"
import { datasetQuery } from "./queries"
import { projectQuery, wristbandQuery } from "@/features/projects/queries"

/** Step 2: the wristband's QR codes, sequential numbers and code list. */
export function DataStep({ wristbandId }: { wristbandId: string }) {
  const { data: wristband } = useSuspenseQuery(wristbandQuery(wristbandId))
  const { data: project } = useSuspenseQuery(projectQuery(wristband.projectId))
  const { data: dataset } = useSuspenseQuery(datasetQuery(wristbandId))

  if (!wristband.qrCode && !wristband.sequentialNumber) {
    return (
      <Empty className="border">
        <EmptyHeader>
          <EmptyMedia variant="icon">
            <IconListNumbers />
          </EmptyMedia>
          <EmptyTitle>No add-ons</EmptyTitle>
          <EmptyDescription>
            This wristband prints the artwork only.
          </EmptyDescription>
        </EmptyHeader>
        <EmptyContent>
          <Button
            variant="outline"
            render={
              <Link
                to="/projects/$projectId/wristbands/$wristbandId"
                params={{ projectId: wristband.projectId, wristbandId }}
              />
            }
          >
            Choose add-ons in Settings
          </Button>
        </EmptyContent>
      </Empty>
    )
  }

  return (
    <div className="flex flex-col gap-6">
      {dataset.locked && <LockBanner wristband={wristband} />}
      <div className="grid gap-6 xl:grid-cols-2">
        {wristband.qrCode && (
          // Fresh state whenever the saved data changes (for example after
          // an import elsewhere).
          <QrCodesCard
            key={`${dataset.qrSource}-${dataset.qrCount}-${dataset.locked}`}
            wristband={wristband}
            dataset={dataset}
          />
        )}
        {wristband.sequentialNumber && (
          <NumberFormatCard
            key={JSON.stringify(dataset.numberFormat) + dataset.locked}
            wristband={wristband}
            dataset={dataset}
          />
        )}
      </div>
      <CodeList project={project} wristband={wristband} dataset={dataset} />
    </div>
  )
}
