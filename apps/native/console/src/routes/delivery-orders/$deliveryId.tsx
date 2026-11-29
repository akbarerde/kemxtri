import { createFileRoute } from "@tanstack/react-router"

import { DocumentPage } from "@/features/sales/document-page"
import { salesDocumentQuery } from "@/features/sales/queries"

export const Route = createFileRoute("/delivery-orders/$deliveryId")({
  loader: ({ context, params }) =>
    context.queryClient.ensureQueryData(
      salesDocumentQuery("delivery", params.deliveryId)
    ),
  component: SalesPage,
})

function SalesPage() {
  const { deliveryId } = Route.useParams()
  return <DocumentPage kind="delivery" id={deliveryId} />
}
