import { queryOptions } from "@tanstack/react-query"

import { api } from "@kemxtri/api-client"

export const organizerPricesQuery = queryOptions({
  queryKey: ["organizer", "prices"],
  queryFn: () => api.organizerPriceDraft(),
})
