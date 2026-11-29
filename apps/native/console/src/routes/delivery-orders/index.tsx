import { createFileRoute } from "@tanstack/react-router"

import { DocumentList } from "@/features/sales/document-list"
import { salesListQuery } from "@/features/sales/queries"

export const Route = createFileRoute("/delivery-orders/")({
  loader: ({ context }) =>
    context.queryClient.ensureQueryData(salesListQuery("delivery")),
  component: () => <DocumentList kind="delivery" />,
})
