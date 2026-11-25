import { createFileRoute } from "@tanstack/react-router"
import { IconShoppingCart } from "@tabler/icons-react"

import { SoonPage } from "@/components/soon-page"

export const Route = createFileRoute("/purchase-orders")({
  component: () => (
    <SoonPage titleKey="nav.purchaseOrder" icon={<IconShoppingCart />} />
  ),
})
