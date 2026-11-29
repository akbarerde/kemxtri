import { createFileRoute } from "@tanstack/react-router"

import { DocumentList } from "@/features/sales/document-list"
import { salesListQuery } from "@/features/sales/queries"

export const Route = createFileRoute("/quotations/")({
  loader: ({ context }) =>
    context.queryClient.ensureQueryData(salesListQuery("quotation")),
  component: () => <DocumentList kind="quotation" />,
})
