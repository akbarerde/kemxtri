import { createFileRoute } from "@tanstack/react-router"

import { StatementPage } from "@/features/finance/cash-bank-page"
import { emptyRange, statementQuery } from "@/features/finance/queries"

export const Route = createFileRoute("/cash-bank/$accountId")({
  loader: ({ context, params }) =>
    context.queryClient.ensureQueryData(
      statementQuery(params.accountId, emptyRange)
    ),
  component: StatementRoute,
})

function StatementRoute() {
  const { accountId } = Route.useParams()
  return <StatementPage accountId={accountId} />
}
