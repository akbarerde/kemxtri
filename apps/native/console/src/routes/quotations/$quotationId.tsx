import { createFileRoute } from "@tanstack/react-router"

import { DocumentPage } from "@/features/sales/document-page"
import { salesDocumentQuery } from "@/features/sales/queries"

export const Route = createFileRoute("/quotations/$quotationId")({
  loader: ({ context, params }) =>
    context.queryClient.ensureQueryData(
      salesDocumentQuery("quotation", params.quotationId)
    ),
  component: SalesPage,
})

function SalesPage() {
  const { quotationId } = Route.useParams()
  return <DocumentPage kind="quotation" id={quotationId} />
}
