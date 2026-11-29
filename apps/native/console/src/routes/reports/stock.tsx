import { createFileRoute } from "@tanstack/react-router"
import { StockReportPage } from "@/features/reports/stock-report"

export const Route = createFileRoute("/reports/stock")({
  component: StockReportPage,
})
