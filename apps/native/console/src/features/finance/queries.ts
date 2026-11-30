import { queryOptions, useQueryClient } from "@tanstack/react-query"

import { api, useServerMutation } from "@workspace/api-client"
import type { DateRange, JournalFilter } from "@workspace/api-client"

export const emptyRange: DateRange = { from: null, to: null }

function financeQuery<T>(
  key: ReadonlyArray<unknown>,
  queryFn: () => Promise<T>
) {
  return queryOptions({
    queryKey: ["finance", ...key],
    queryFn,
    networkMode: "always",
  })
}

export const accountsQuery = financeQuery(["accounts"], api.listFinanceAccounts)
export const cashBankQuery = financeQuery(
  ["cash-bank"],
  api.listFinanceCashBankAccounts
)
export const transfersQuery = financeQuery(
  ["transfers"],
  api.listFinanceTransfers
)
export const expensesQuery = financeQuery(["expenses"], api.listFinanceExpenses)

export const journalQuery = (filter: JournalFilter) =>
  financeQuery(["journal", filter], () => api.listFinanceEntries(filter))
export const entryQuery = (id: string) =>
  financeQuery(["entry", id], () => api.getFinanceEntry(id))
export const sourceEntryQuery = (source: string, id: string) =>
  financeQuery(["source-entry", source, id], () =>
    api.financeEntryForSource(source, id)
  )
export const expenseQuery = (id: string) =>
  financeQuery(["expense", id], () => api.getFinanceExpense(id))
export const statementQuery = (id: string, dates: DateRange) =>
  financeQuery(["statement", id, dates], () =>
    api.getFinanceStatement(id, dates)
  )

export function useFinanceMutation<T, TInput>(
  mutationFn: (input: TInput) => Promise<T>
) {
  const client = useQueryClient()
  return useServerMutation(mutationFn, {
    onSuccess: () => client.invalidateQueries({ queryKey: ["finance"] }),
  })
}
