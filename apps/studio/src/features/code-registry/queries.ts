import { keepPreviousData, queryOptions } from "@tanstack/react-query"

import { commands } from "@/lib/ipc/bindings"

/** Searches start at this many characters. */
export const MIN_SEARCH = 3

/** How many UIDs are active and retired. */
export const codeTotalsQuery = queryOptions({
  queryKey: ["code-registry", "totals"],
  queryFn: () => commands.codeTotals(),
})

/** Issued codes containing `query` (any case), an exact match first. */
export const codeSearchQuery = (query: string) =>
  queryOptions({
    queryKey: ["code-registry", "search", query],
    queryFn: () => commands.searchCodes(query),
    enabled: query.length >= MIN_SEARCH,
    placeholderData: keepPreviousData,
  })
