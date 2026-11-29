import { createFileRoute } from "@tanstack/react-router"

import { PurchaseList } from "@/features/purchasing/purchase-list"
import { purchaseListQuery } from "@/features/purchasing/model"

export const Route = createFileRoute("/payments-made/")({
  loader: ({ context }) =>
    context.queryClient.ensureQueryData(purchaseListQuery("payment")),
  component: () => <PurchaseList kind="payment" />,
})
