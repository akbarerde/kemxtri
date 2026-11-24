import { useSuspenseQuery } from "@tanstack/react-query"

import { LockBanner } from "./lock-banner"
import { dataQuery } from "./queries"
import { wristbandQuery } from "@/features/projects/queries"

/** The Data tab: rebuilt in the next task. */
export function DataStep({ wristbandId }: { wristbandId: string }) {
  const { data: wristband } = useSuspenseQuery(wristbandQuery(wristbandId))
  const { data } = useSuspenseQuery(dataQuery(wristbandId))
  return (
    <div className="flex flex-col gap-6">
      {data.locked && <LockBanner wristband={wristband} />}
    </div>
  )
}
