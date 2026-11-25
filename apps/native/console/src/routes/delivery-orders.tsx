import { createFileRoute } from "@tanstack/react-router"
import { IconTruckDelivery } from "@tabler/icons-react"

import { SoonPage } from "@/components/soon-page"

export const Route = createFileRoute("/delivery-orders")({
  component: () => (
    <SoonPage titleKey="nav.deliveryOrder" icon={<IconTruckDelivery />} />
  ),
})
