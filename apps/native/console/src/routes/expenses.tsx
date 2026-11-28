import { createFileRoute } from "@tanstack/react-router"
import { IconReceipt2 } from "@tabler/icons-react"

import { SoonPage } from "@/components/soon-page"

export const Route = createFileRoute("/expenses")({
  component: () => <SoonPage titleKey="nav.expense" icon={<IconReceipt2 />} />,
})
