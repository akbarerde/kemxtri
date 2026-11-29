import { createFileRoute } from "@tanstack/react-router"

import { JournalPage } from "@/features/finance/journal-page"
import { emptyRange, journalQuery } from "@/features/finance/queries"

export const Route = createFileRoute("/journal/")({
  loader: ({ context }) =>
    context.queryClient.ensureQueryData(
      journalQuery({ dates: emptyRange, status: null, source: null })
    ),
  component: JournalPage,
})
