import {
  queryOptions,
  useMutation,
  useQueryClient,
} from "@tanstack/react-query"

import { commands } from "@/lib/ipc/bindings"
import type { DateRange, JournalFilter } from "@/lib/ipc/bindings"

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

export const accountsQuery = financeQuery(
  ["accounts"],
  commands.listFinanceAccounts
)
export const cashBankQuery = financeQuery(
  ["cash-bank"],
  commands.listFinanceCashBankAccounts
)
export const transfersQuery = financeQuery(
  ["transfers"],
  commands.listFinanceTransfers
)
export const expensesQuery = financeQuery(
  ["expenses"],
  commands.listFinanceExpenses
)

export const journalQuery = (filter: JournalFilter) =>
  financeQuery(["journal", filter], () => commands.listFinanceEntries(filter))
export const entryQuery = (id: string) =>
  financeQuery(["entry", id], () => commands.getFinanceEntry(id))
export const sourceEntryQuery = (source: string, id: string) =>
  financeQuery(["source-entry", source, id], () =>
    commands.financeEntryForSource(source, id)
  )
export const expenseQuery = (id: string) =>
  financeQuery(["expense", id], () => commands.getFinanceExpense(id))
export const statementQuery = (id: string, dates: DateRange) =>
  financeQuery(["statement", id, dates], () =>
    commands.getFinanceStatement(id, dates)
  )

export function useFinanceMutation<T, TInput>(
  mutationFn: (input: TInput) => Promise<T>
) {
  const client = useQueryClient()
  return useMutation({
    mutationFn,
    networkMode: "always",
    onSuccess: () => client.invalidateQueries({ queryKey: ["finance"] }),
  })
}
