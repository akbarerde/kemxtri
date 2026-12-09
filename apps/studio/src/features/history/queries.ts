import { queryOptions } from "@tanstack/react-query"

import { commands } from "@/lib/ipc/bindings"

/** Every Generate run, newest first, with project and wristband names. */
export const exportHistoryQuery = queryOptions({
  queryKey: ["export-history"],
  queryFn: () => commands.exportHistory(),
})
