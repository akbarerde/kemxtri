import { createFileRoute } from "@tanstack/react-router"
import { IconCreditCard } from "@tabler/icons-react"

import { SoonPage } from "@/components/soon-page"

export const Route = createFileRoute("/payments-made")({
  component: () => (
    <SoonPage titleKey="nav.paymentMade" icon={<IconCreditCard />} />
  ),
})
