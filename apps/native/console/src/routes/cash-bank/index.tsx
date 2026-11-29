import { createFileRoute } from "@tanstack/react-router"

import { CashBankPage } from "@/features/finance/cash-bank-page"
import {
  accountsQuery,
  cashBankQuery,
  transfersQuery,
} from "@/features/finance/queries"

export const Route = createFileRoute("/cash-bank/")({
  loader: ({ context }) =>
    Promise.all([
      context.queryClient.ensureQueryData(cashBankQuery),
      context.queryClient.ensureQueryData(accountsQuery),
      context.queryClient.ensureQueryData(transfersQuery),
    ]),
  component: CashBankPage,
})
