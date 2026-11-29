import { createFileRoute } from "@tanstack/react-router"

import { DocumentList } from "@/features/sales/document-list"
import { salesListQuery } from "@/features/sales/queries"

export const Route = createFileRoute("/invoices/")({
  loader: ({ context }) =>
    context.queryClient.ensureQueryData(salesListQuery("invoice")),
  component: () => <DocumentList kind="invoice" />,
})
