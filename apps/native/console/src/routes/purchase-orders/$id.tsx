import { createFileRoute } from "@tanstack/react-router"

import { purchaseOrderQuery } from "@/features/purchasing/model"
import { PurchaseOrderPage } from "@/features/purchasing/purchase-order"

export const Route = createFileRoute("/purchase-orders/$id")({
  loader: ({ context, params }) =>
    context.queryClient.ensureQueryData(purchaseOrderQuery(params.id)),
  component: DocumentRoute,
})

function DocumentRoute() {
  const { id } = Route.useParams()
  return <PurchaseOrderPage id={id} />
}
