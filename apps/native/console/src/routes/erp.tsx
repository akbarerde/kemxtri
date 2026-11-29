import { createFileRoute } from "@tanstack/react-router"

import { ErpDashboardPage } from "@/features/erp-dashboard/erp-dashboard-page"

export const Route = createFileRoute("/erp")({
  component: ErpDashboardPage,
})
