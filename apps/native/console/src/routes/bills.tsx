import { createFileRoute } from "@tanstack/react-router"
import { IconReceipt } from "@tabler/icons-react"

import { SoonPage } from "@/components/soon-page"

export const Route = createFileRoute("/bills")({
  component: () => <SoonPage titleKey="nav.bill" icon={<IconReceipt />} />,
})
