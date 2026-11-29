import { createFileRoute } from "@tanstack/react-router"

import { PurchaseList } from "@/features/purchasing/purchase-list"
import { purchaseListQuery } from "@/features/purchasing/model"

export const Route = createFileRoute("/bills/")({
  loader: ({ context }) =>
    context.queryClient.ensureQueryData(purchaseListQuery("bill")),
  component: () => <PurchaseList kind="bill" />,
})
