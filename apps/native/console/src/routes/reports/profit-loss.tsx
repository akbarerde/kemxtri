import { createFileRoute } from "@tanstack/react-router"
import { IconReportMoney } from "@tabler/icons-react"

import { SoonPage } from "@/components/soon-page"

export const Route = createFileRoute("/reports/profit-loss")({
  component: () => (
    <SoonPage titleKey="nav.report.profitLoss" icon={<IconReportMoney />} />
  ),
})
