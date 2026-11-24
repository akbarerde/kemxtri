import { queryOptions } from "@tanstack/react-query"

import { commands } from "@/lib/ipc/bindings"

export const dashboardQuery = queryOptions({
  queryKey: ["dashboard"],
  // Days are bucketed in the window's time zone.
  queryFn: () => commands.dashboardOverview(-new Date().getTimezoneOffset()),
})
