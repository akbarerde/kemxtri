import { createFileRoute } from "@tanstack/react-router"

import { JournalEntryPage } from "@/features/finance/journal-page"
import { accountsQuery, entryQuery } from "@/features/finance/queries"

export const Route = createFileRoute("/journal/$entryId")({
  loader: ({ context, params }) =>
    Promise.all([
      context.queryClient.ensureQueryData(entryQuery(params.entryId)),
      context.queryClient.ensureQueryData(accountsQuery),
    ]),
  component: JournalEntryRoute,
})

function JournalEntryRoute() {
  const { entryId } = Route.useParams()
  return <JournalEntryPage entryId={entryId} />
}
