import { createFileRoute } from "@tanstack/react-router"
import { IconScale } from "@tabler/icons-react"

import { SoonPage } from "@/components/soon-page"

export const Route = createFileRoute("/reports/balance-sheet")({
  component: () => (
    <SoonPage titleKey="nav.report.balanceSheet" icon={<IconScale />} />
  ),
})
