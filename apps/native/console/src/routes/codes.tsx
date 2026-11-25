import { useQuery } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"

import { CodeSearch } from "@/features/codes/code-search"
import { codeTotalsQuery } from "@/features/codes/queries"
import { useT } from "@/lib/i18n"

export const Route = createFileRoute("/codes")({
  component: CodeRegistryPage,
})

function CodeRegistryPage() {
  const totals = useQuery(codeTotalsQuery)
  const t = useT()

  return (
    <div className="flex flex-1 flex-col gap-6 p-4 lg:p-6">
      <div className="flex flex-col gap-1">
        <h1 className="font-heading text-2xl font-semibold tracking-tight">
          {t("registry.title")}
        </h1>
        <p className="text-sm text-muted-foreground">
          {t("registry.description")}
        </p>
        {totals.data && (
          <p className="text-sm tabular-nums" data-slot="code-totals">
            {t("registry.totals", {
              active: totals.data.active,
              retired: totals.data.retired,
            })}
          </p>
        )}
      </div>
      <CodeSearch />
    </div>
  )
}
