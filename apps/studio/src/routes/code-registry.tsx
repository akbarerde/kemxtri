import { useQuery } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"

import { StatCards, StatCardsSkeleton } from "@/components/stat-cards"
import { CodeSearch } from "@/features/code-registry/code-search"
import { codeTotalsQuery } from "@/features/code-registry/queries"
import { useT } from "@/lib/i18n"
import { commandErrorMessage } from "@/lib/ipc/errors"

export const Route = createFileRoute("/code-registry")({
  component: CodeRegistryPage,
})

/** How many UIDs exist, then a search that finds where one was printed. */
function CodeRegistryPage() {
  const totals = useQuery(codeTotalsQuery)
  const t = useT()

  return (
    <div className="@container/main flex flex-1 flex-col gap-6 p-4 lg:p-6">
      <div className="flex flex-col gap-1">
        <h1 className="font-heading text-2xl font-semibold tracking-tight">
          {t("registry.title")}
        </h1>
        <p className="text-sm text-muted-foreground">
          {t("registry.description")}
        </p>
      </div>
      {totals.isPending ? (
        <StatCardsSkeleton />
      ) : totals.isError ? (
        <p className="text-sm text-destructive" role="alert">
          {commandErrorMessage(totals.error)}
        </p>
      ) : (
        <StatCards
          cards={[
            {
              title: t("registry.cards.active"),
              value: totals.data.active,
              footer: t("registry.cards.activeNote"),
            },
            {
              title: t("registry.cards.retired"),
              value: totals.data.retired,
              footer: t("registry.cards.retiredNote"),
            },
            {
              title: t("registry.cards.total"),
              value: totals.data.active + totals.data.retired,
              footer: t("registry.cards.totalNote"),
            },
          ]}
        />
      )}
      <CodeSearch />
    </div>
  )
}
