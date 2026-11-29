import { createFileRoute } from "@tanstack/react-router"

import { DocumentList } from "@/features/sales/document-list"
import { salesListQuery } from "@/features/sales/queries"

export const Route = createFileRoute("/payments-received/")({
  loader: ({ context }) =>
    context.queryClient.ensureQueryData(salesListQuery("payment")),
  component: () => <DocumentList kind="payment" />,
})
