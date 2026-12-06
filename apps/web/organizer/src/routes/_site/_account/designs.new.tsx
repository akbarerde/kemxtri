import { createFileRoute, useNavigate } from "@tanstack/react-router"
import { useState } from "react"
import { z } from "zod"
import { Button } from "@kemxtri/ui/components/button"
import { createDesign } from "@/lib/design-revisions"
import type { DesignErrorCode } from "@/lib/design-proof"
import { useT } from "@/lib/i18n"

/**
 * Starts the design of one order item. Order items arrive with the cart, so
 * until then the organizer, activity and variant come from the link.
 */
export const Route = createFileRoute("/_site/_account/designs/new")({
  validateSearch: z.object({
    organizerId: z.uuid(),
    activityId: z.uuid(),
    variantId: z.string().min(1).max(40).default("paper-art"),
  }),
  component: NewDesign,
})

function NewDesign() {
  const t = useT()
  const search = Route.useSearch()
  const navigate = useNavigate()
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<DesignErrorCode>()

  async function start() {
    setBusy(true)
    setError(undefined)
    try {
      const created = await createDesign(search)
      if ("error" in created) {
        setError(created.error)
        return
      }
      await navigate({
        to: "/designs/$designId",
        params: { designId: created.id },
      })
    } catch {
      setError("unavailable")
    } finally {
      setBusy(false)
    }
  }

  return (
    <section className="mx-auto flex max-w-xl flex-col gap-4">
      <h1 className="font-heading text-4xl font-semibold">
        {t("design.new.title")}
      </h1>
      <p className="text-sm text-muted-foreground">{t("design.new.help")}</p>
      <div className="flex flex-wrap items-center gap-3">
        <Button type="button" disabled={busy} onClick={start}>
          {t("design.new.start")}
        </Button>
        {error && (
          <p role="alert" className="text-sm text-destructive">
            {t(`design.${error}`)}
          </p>
        )}
      </div>
    </section>
  )
}
