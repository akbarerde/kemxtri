import { createFileRoute } from "@tanstack/react-router"

import { ExpensePage } from "@/features/finance/expenses-page"
import { accountsQuery, expenseQuery } from "@/features/finance/queries"
import { partnersQuery } from "@/features/partners/queries"

export const Route = createFileRoute("/expenses/$expenseId")({
  loader: async ({ context, params }) => {
    const [expense] = await Promise.all([
      context.queryClient.ensureQueryData(expenseQuery(params.expenseId)),
      context.queryClient.ensureQueryData(accountsQuery),
    ])
    if (expense.status === "draft") {
      await context.queryClient.ensureQueryData(partnersQuery("supplier"))
    }
  },
  component: ExpenseRoute,
})

function ExpenseRoute() {
  const { expenseId } = Route.useParams()
  return <ExpensePage expenseId={expenseId} />
}
