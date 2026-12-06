import { queryOptions } from "@tanstack/react-query"

import { api } from "@kemxtri/api-client"

export const companyQuery = queryOptions({
  queryKey: ["sales", "company"],
  networkMode: "always",
  queryFn: () => api.salesGetCompany(),
})
