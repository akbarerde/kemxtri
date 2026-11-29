import { createFileRoute } from "@tanstack/react-router"

import { goodsReceiptQuery } from "@/features/purchasing/model"
import { GoodsReceiptPage } from "@/features/purchasing/documents-from-order"

export const Route = createFileRoute("/goods-receipts/$id")({
  loader: ({ context, params }) =>
    context.queryClient.ensureQueryData(goodsReceiptQuery(params.id)),
  component: DocumentRoute,
})

function DocumentRoute() {
  const { id } = Route.useParams()
  return <GoodsReceiptPage id={id} />
}
