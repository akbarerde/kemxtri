import { createFileRoute } from "@tanstack/react-router"
import { IconClipboardList } from "@tabler/icons-react"

import { SoonPage } from "@/components/soon-page"

export const Route = createFileRoute("/sales-orders")({
  component: () => (
    <SoonPage titleKey="nav.salesOrder" icon={<IconClipboardList />} />
  ),
})
