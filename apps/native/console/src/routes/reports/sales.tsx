import { createFileRoute } from "@tanstack/react-router"
import { IconChartLine } from "@tabler/icons-react"

import { SoonPage } from "@/components/soon-page"

export const Route = createFileRoute("/reports/sales")({
  component: () => (
    <SoonPage titleKey="nav.report.sales" icon={<IconChartLine />} />
  ),
})
