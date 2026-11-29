import { createFileRoute } from "@tanstack/react-router"

import { paymentMadeQuery } from "@/features/purchasing/model"
import { PaymentMadePage } from "@/features/purchasing/payment-made"

export const Route = createFileRoute("/payments-made/$id")({
  loader: ({ context, params }) =>
    context.queryClient.ensureQueryData(paymentMadeQuery(params.id)),
  component: DocumentRoute,
})

function DocumentRoute() {
  const { id } = Route.useParams()
  return <PaymentMadePage id={id} />
}
