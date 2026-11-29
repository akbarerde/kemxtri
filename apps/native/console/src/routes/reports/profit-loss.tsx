import { createFileRoute } from "@tanstack/react-router"
import { ProfitLossPage } from "@/features/reports/financial-reports"

export const Route = createFileRoute("/reports/profit-loss")({
  component: ProfitLossPage,
})
