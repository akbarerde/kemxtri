import { createFileRoute } from "@tanstack/react-router"
import { PurchasingReportPage } from "@/features/reports/trade-reports"

export const Route = createFileRoute("/reports/purchasing")({
  component: PurchasingReportPage,
})
