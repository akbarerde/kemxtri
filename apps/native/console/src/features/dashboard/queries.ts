import { queryOptions } from "@tanstack/react-query"

import { commands } from "@/lib/ipc/bindings"

export const dashboardQuery = queryOptions({
  queryKey: ["dashboard"],
  queryFn: () => commands.dashboardOverview(),
})
