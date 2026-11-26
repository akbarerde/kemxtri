import { queryOptions } from "@tanstack/react-query"

import { commands } from "@/lib/ipc/bindings"

/** What Generate would write: rows, sheets, New rows only, file names. */
export const generatePlanQuery = (wristbandId: string) =>
  queryOptions({
    queryKey: ["generate-plan", wristbandId],
    queryFn: () => commands.generatePlan(wristbandId),
    // The data or the runs may have changed since the last open.
    gcTime: 0,
  })
