import { createFileRoute } from "@tanstack/react-router"

import { DocumentPage } from "@/features/sales/document-page"
import { salesDocumentQuery } from "@/features/sales/queries"

export const Route = createFileRoute("/payments-received/$paymentId")({
  loader: ({ context, params }) =>
    context.queryClient.ensureQueryData(
      salesDocumentQuery("payment", params.paymentId)
    ),
  component: SalesPage,
})

function SalesPage() {
  const { paymentId } = Route.useParams()
  return <DocumentPage kind="payment" id={paymentId} />
}
