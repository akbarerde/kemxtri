import { queryOptions } from "@tanstack/react-query"

import { commands } from "@/lib/ipc/bindings"

export const companyQuery = queryOptions({
  queryKey: ["sales", "company"],
  networkMode: "always",
  queryFn: () => commands.salesGetCompany(),
})
