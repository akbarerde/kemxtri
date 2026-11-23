import { queryOptions } from "@tanstack/react-query"

import { commands } from "./bindings"

export const appInfoQuery = queryOptions({
  queryKey: ["app-info"],
  queryFn: () => commands.appInfo(),
  staleTime: Infinity,
})
