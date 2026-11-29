import { createFileRoute } from "@tanstack/react-router"

import { DocumentPage } from "@/features/sales/document-page"
import { salesDocumentQuery } from "@/features/sales/queries"

export const Route = createFileRoute("/invoices/$invoiceId")({
  loader: ({ context, params }) =>
    context.queryClient.ensureQueryData(
      salesDocumentQuery("invoice", params.invoiceId)
    ),
  component: SalesPage,
})

function SalesPage() {
  const { invoiceId } = Route.useParams()
  return <DocumentPage kind="invoice" id={invoiceId} />
}
