import { createFileRoute } from "@tanstack/react-router"

import { AccountsPage } from "@/features/finance/accounts-page"
import { accountsQuery } from "@/features/finance/queries"

export const Route = createFileRoute("/accounts")({
  loader: ({ context }) => context.queryClient.ensureQueryData(accountsQuery),
  component: AccountsPage,
})
