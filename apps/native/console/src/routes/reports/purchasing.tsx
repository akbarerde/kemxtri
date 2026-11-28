import { createFileRoute } from "@tanstack/react-router"
import { IconChartBar } from "@tabler/icons-react"

import { SoonPage } from "@/components/soon-page"

export const Route = createFileRoute("/reports/purchasing")({
  component: () => (
    <SoonPage titleKey="nav.report.purchasing" icon={<IconChartBar />} />
  ),
})
