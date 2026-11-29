import { createFileRoute } from "@tanstack/react-router"
import { BalanceSheetPage } from "@/features/reports/financial-reports"

export const Route = createFileRoute("/reports/balance-sheet")({
  component: BalanceSheetPage,
})
