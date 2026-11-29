import { createFileRoute } from "@tanstack/react-router"

import { DocumentPage } from "@/features/sales/document-page"
import { salesDocumentQuery } from "@/features/sales/queries"

export const Route = createFileRoute("/sales-orders/$orderId")({
  loader: ({ context, params }) =>
    context.queryClient.ensureQueryData(
      salesDocumentQuery("order", params.orderId)
    ),
  component: SalesPage,
})

function SalesPage() {
  const { orderId } = Route.useParams()
  return <DocumentPage kind="order" id={orderId} />
}
