import { createFileRoute } from "@tanstack/react-router"

import { ExpensesPage } from "@/features/finance/expenses-page"
import { accountsQuery, expensesQuery } from "@/features/finance/queries"

export const Route = createFileRoute("/expenses/")({
  loader: ({ context }) =>
    Promise.all([
      context.queryClient.ensureQueryData(expensesQuery),
      context.queryClient.ensureQueryData(accountsQuery),
    ]),
  component: ExpensesPage,
})
