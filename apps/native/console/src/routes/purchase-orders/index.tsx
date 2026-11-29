import { createFileRoute } from "@tanstack/react-router"

import { PurchaseList } from "@/features/purchasing/purchase-list"
import { purchaseListQuery } from "@/features/purchasing/model"

export const Route = createFileRoute("/purchase-orders/")({
  loader: ({ context }) =>
    context.queryClient.ensureQueryData(purchaseListQuery("order")),
  component: () => <PurchaseList kind="order" />,
})
