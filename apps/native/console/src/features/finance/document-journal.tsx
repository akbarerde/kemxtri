import { useQuery } from "@tanstack/react-query"
import { Link } from "@tanstack/react-router"

import { useT } from "@/lib/i18n"
import { accountName } from "./format"
import { accountsQuery, entryQuery, sourceEntryQuery } from "./queries"

export function DocumentJournal({
  source,
  sourceId,
  cashSide,
}: {
  source: string
  sourceId: string
  cashSide?: "debit" | "credit"
}) {
  const t = useT()
  const { data: entry } = useQuery(sourceEntryQuery(source, sourceId))
  const { data: details } = useQuery({
    ...entryQuery(entry?.id ?? ""),
    enabled: Boolean(entry && cashSide),
  })
  const { data: accounts } = useQuery({
    ...accountsQuery,
    enabled: Boolean(entry && cashSide),
  })
  if (!entry) return null

  const line =
    cashSide &&
    details?.lines.find(
      (item) => (cashSide === "debit" ? item.debitSen : item.creditSen) !== "0"
    )
  const account = line && accounts?.find((item) => item.id === line.accountId)
  return (
    <div className="flex flex-col items-start gap-1 text-sm">
      <Link
        className="font-medium underline underline-offset-4"
        to="/journal/$entryId"
        params={{ entryId: entry.id }}
      >
        {t("finance.journalEntryNumber", { number: entry.number })}
      </Link>
      {account && (
        <p>
          <span className="text-muted-foreground">
            {t(
              cashSide === "debit" ? "finance.receivedInto" : "finance.paidFrom"
            )}
          </span>
          {" · "}
          {accountName(account)}
        </p>
      )}
    </div>
  )
}
