import { useQuery } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"

import { CodeSearch } from "@/features/codes/code-search"
import { codeTotalsQuery } from "@/features/codes/queries"
import { formatCount } from "@/lib/format"

export const Route = createFileRoute("/codes")({
  component: CodeRegistryPage,
})

function CodeRegistryPage() {
  const totals = useQuery(codeTotalsQuery)

  return (
    <div className="flex flex-1 flex-col gap-6 p-4 lg:p-6">
      <div className="flex flex-col gap-1">
        <h1 className="font-heading text-2xl font-semibold tracking-tight">
          Code Registry
        </h1>
        <p className="text-sm text-muted-foreground">
          Every UID issued on this PC. A retired code was removed from its data
          and is never issued again.
        </p>
        {totals.data && (
          <p className="text-sm tabular-nums" data-slot="code-totals">
            {formatCount(totals.data.active)} active ·{" "}
            {formatCount(totals.data.retired)} retired
          </p>
        )}
      </div>
      <CodeSearch />
    </div>
  )
}
