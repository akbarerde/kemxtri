import { createFileRoute } from "@tanstack/react-router"
import { SalesReportPage } from "@/features/reports/trade-reports"

export const Route = createFileRoute("/reports/sales")({
  component: SalesReportPage,
})
