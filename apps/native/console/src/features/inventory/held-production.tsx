import { useQuery, useQueryClient } from "@tanstack/react-query"
import { toast } from "sonner"
import { api, useServerMutation } from "@workspace/api-client"
import type { HeldRunDto } from "@workspace/api-client"
import { Badge } from "@workspace/ui/components/badge"
import { Button } from "@workspace/ui/components/button"
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyTitle,
} from "@workspace/ui/components/empty"
import { Spinner } from "@workspace/ui/components/spinner"

import { toastError } from "@/lib/conflict"
import { useT } from "@/lib/i18n"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { useIsOwner } from "@/lib/role"

const heldQuery = {
  queryKey: ["studio", "held-production"],
  queryFn: () => api.studioHeldProduction(),
  networkMode: "always",
} as const

/**
 * Inventory → Held production: runs Studio printed offline that found the
 * stock gone when they were reported. An Owner receives stock, then Books
 * each: its sheets leave stock and the production journal is written.
 */
export function HeldProduction() {
  const t = useT()
  const { data, error } = useQuery(heldQuery)
  const isOwner = useIsOwner()

  return (
    <section className="flex flex-col gap-3" data-testid="held-production">
      <div className="flex flex-col gap-1">
        <h2 className="font-heading text-lg font-medium">
          {t("inventory.heldProduction")}
        </h2>
        <p className="text-sm text-muted-foreground">
          {t("inventory.heldProductionHint")}
        </p>
      </div>
      {!data ? (
        error ? (
          <p role="alert" className="text-sm text-destructive">
            {commandErrorMessage(error)}
          </p>
        ) : (
          <Spinner />
        )
      ) : data.length === 0 ? (
        <Empty className="border">
          <EmptyHeader>
            <EmptyTitle>{t("inventory.heldNone")}</EmptyTitle>
            <EmptyDescription>{t("inventory.heldNoneHint")}</EmptyDescription>
          </EmptyHeader>
        </Empty>
      ) : (
        <ul className="divide-y rounded-xl border bg-card">
          {data.map((run) => (
            <HeldRow key={run.runKey} run={run} canBook={isOwner} />
          ))}
        </ul>
      )}
    </section>
  )
}

function HeldRow({ run, canBook }: { run: HeldRunDto; canBook: boolean }) {
  const t = useT()
  const client = useQueryClient()
  const book = useServerMutation(
    (runKey: string) => api.studioBookHeld(runKey),
    {
      topics: ["inventory", "finance"],
      onSuccess: () => client.invalidateQueries({ queryKey: ["studio"] }),
    }
  )
  return (
    <li
      data-testid="held-run"
      className="flex flex-col gap-3 px-5 py-4 sm:flex-row sm:items-center sm:justify-between sm:gap-8"
    >
      <div className="flex min-w-0 flex-col gap-0.5">
        <span className="flex flex-wrap items-center gap-2 text-sm font-medium">
          {run.projectName} · {run.wristbandName}
          <Badge variant="outline">
            {t("inventory.heldSheets", {
              count: run.sheets,
              material: run.material,
            })}
          </Badge>
        </span>
        <span className="text-sm text-muted-foreground">
          {t("inventory.heldPrinted", {
            at: t.dateTime(run.printedAtMs),
          })}
        </span>
        <span className="text-sm text-destructive">
          {t("error.inventory.insufficientStockShort")}
        </span>
      </div>
      {canBook && (
        <Button
          size="sm"
          data-testid="book-held"
          disabled={book.isPending}
          onClick={() =>
            book.mutate(run.runKey, {
              onSuccess: () => toast.success(t("inventory.heldBooked")),
              onError: toastError,
            })
          }
        >
          {book.isPending && <Spinner data-icon="inline-start" />}
          {t("inventory.heldBook")}
        </Button>
      )}
    </li>
  )
}
