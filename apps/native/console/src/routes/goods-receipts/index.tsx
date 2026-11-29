import { createFileRoute } from "@tanstack/react-router"

import { PurchaseList } from "@/features/purchasing/purchase-list"
import { purchaseListQuery } from "@/features/purchasing/model"

export const Route = createFileRoute("/goods-receipts/")({
  loader: ({ context }) =>
    context.queryClient.ensureQueryData(purchaseListQuery("receipt")),
  component: () => <PurchaseList kind="receipt" />,
})
