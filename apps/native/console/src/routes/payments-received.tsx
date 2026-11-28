import { createFileRoute } from "@tanstack/react-router"
import { IconCashBanknote } from "@tabler/icons-react"

import { SoonPage } from "@/components/soon-page"

export const Route = createFileRoute("/payments-received")({
  component: () => (
    <SoonPage titleKey="nav.paymentReceived" icon={<IconCashBanknote />} />
  ),
})
