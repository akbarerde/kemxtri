import { createFileRoute } from "@tanstack/react-router"
import { IconClipboardCheck } from "@tabler/icons-react"

import { SoonPage } from "@/components/soon-page"

export const Route = createFileRoute("/stock-opname")({
  component: () => (
    <SoonPage titleKey="nav.stockOpname" icon={<IconClipboardCheck />} />
  ),
})
