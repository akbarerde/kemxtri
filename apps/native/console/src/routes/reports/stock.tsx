import { createFileRoute } from "@tanstack/react-router"
import { IconChartPie } from "@tabler/icons-react"

import { SoonPage } from "@/components/soon-page"

export const Route = createFileRoute("/reports/stock")({
  component: () => (
    <SoonPage titleKey="nav.report.stock" icon={<IconChartPie />} />
  ),
})
