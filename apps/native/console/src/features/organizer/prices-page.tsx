import { useState } from "react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { Badge } from "@workspace/ui/components/badge"
import { Button } from "@workspace/ui/components/button"
import { Spinner } from "@workspace/ui/components/spinner"
import { toast } from "sonner"

import { useT } from "@/lib/i18n"
import { commands } from "@/lib/ipc/bindings"
import type { OrganizerPriceDraftDto_Serialize } from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { PriceTableEditor } from "./price-table-editor"
import { organizerPricesQuery, useOrganizerSyncEvents } from "./queries"

export function OrganizerPricesPage() {
  const t = useT()
  const { data, error } = useQuery(organizerPricesQuery)
  useOrganizerSyncEvents()
  return (
    <div className="flex flex-col gap-6 p-4 lg:p-6">
      <header className="flex flex-wrap items-start justify-between gap-3">
        <div className="flex flex-col gap-1">
          <h1 className="font-heading text-2xl font-semibold tracking-tight">
            {t("nav.organizerPrices")}
          </h1>
          <p className="text-sm text-muted-foreground">
            {t("organizer.priceDescription")}
          </p>
        </div>
        {data && (
          <Badge variant="outline" role="status">
            {data.publishedVersion === null
              ? t("organizer.unpublished")
              : t(
                  data.waitingToSend
                    ? "organizer.waitingToSend"
                    : "organizer.published",
                  { version: data.publishedVersion }
                )}
          </Badge>
        )}
      </header>
      {data ? (
        <PriceForm draft={data} />
      ) : error ? (
        <p role="alert" className="text-sm text-destructive">
          {commandErrorMessage(error)}
        </p>
      ) : (
        <Spinner />
      )}
    </div>
  )
}

function PriceForm({ draft }: { draft: OrganizerPriceDraftDto_Serialize }) {
  const t = useT()
  const queryClient = useQueryClient()
  const [table, setTable] = useState(draft.table)
  const save = useMutation({
    mutationFn: async (publish: boolean) => {
      // The Console assigns the timestamp and version when publishing.
      const input = { ...table, publishedAtMs: 0 }
      if (publish) await commands.publishOrganizerPrices(input)
      else await commands.saveOrganizerPriceDraft(input)
    },
    onSuccess: (_, publish) => {
      void queryClient.invalidateQueries({
        queryKey: organizerPricesQuery.queryKey,
      })
      if (!publish) toast.success(t("organizer.draftSaved"))
    },
  })

  return (
    <form
      className="flex min-w-0 flex-col gap-5"
      onSubmit={(event) => {
        event.preventDefault()
        if (save.isPending) return
        const submitter = event.nativeEvent.submitter
        save.mutate(submitter?.id === "publish-organizer-prices")
      }}
    >
      <fieldset
        className="min-w-0"
        disabled={save.isPending}
        aria-label={t("nav.organizerPrices")}
      >
        <PriceTableEditor
          table={table}
          setTable={setTable}
          available={draft.availableMaterials}
          disabled={save.isPending}
        />
      </fieldset>
      {save.error && (
        <p role="alert" className="text-sm text-destructive">
          {commandErrorMessage(save.error)}
        </p>
      )}
      <div className="flex flex-wrap justify-end gap-2">
        <Button
          variant="outline"
          type="submit"
          disabled={save.isPending || !table.materials.length}
        >
          {t("organizer.saveDraft")}
        </Button>
        <Button
          id="publish-organizer-prices"
          type="submit"
          disabled={save.isPending || !table.materials.length}
        >
          {t("organizer.publish")}
        </Button>
      </div>
    </form>
  )
}
