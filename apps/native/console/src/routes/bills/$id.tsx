import { createFileRoute } from "@tanstack/react-router"

import { purchaseBillQuery } from "@/features/purchasing/model"
import { PurchaseBillPage } from "@/features/purchasing/documents-from-order"

export const Route = createFileRoute("/bills/$id")({
  loader: ({ context, params }) =>
    context.queryClient.ensureQueryData(purchaseBillQuery(params.id)),
  component: DocumentRoute,
})

function DocumentRoute() {
  const { id } = Route.useParams()
  return <PurchaseBillPage id={id} />
}
