import { createFileRoute, useRouter } from "@tanstack/react-router"
import { useState } from "react"
import { Button } from "@kemxtri/ui/components/button"
import { DesignEditor } from "@/components/design-editor"
import {
  approveRevision,
  listRevisions,
  revisionRenderer,
} from "@/lib/design-revisions"
import type { Revision } from "@/lib/design-revisions"
import type { DesignErrorCode, FixtureDraft } from "@/lib/design-proof"
import { useT } from "@/lib/i18n"

export const Route = createFileRoute("/_site/_account/designs/$designId")({
  loader: ({ params }) => listRevisions(params.designId),
  component: DesignRevisions,
  errorComponent: Unavailable,
})

// Starting values until a saved layout is reloaded into the form (F03-04).
const draft: FixtureDraft = {
  quantity: 100,
  number: {
    prefix: "KX",
    start_from: 1,
    digits: 6,
    rect: { x_mm: 124, y_mm: 6, width_mm: 28, height_mm: 8 },
    size_pt: 6,
    rgb: [0, 0, 0],
  },
  qr: {
    prefix: "KX",
    uid_digits: 10,
    x_mm: 185,
    y_mm: 4,
    size_mm: 12,
    rgb: [0, 0, 0],
  },
}

function Unavailable() {
  const t = useT()
  return <p role="alert">{t("design.forbidden")}</p>
}

function DesignRevisions() {
  const t = useT()
  const { designId } = Route.useParams()
  const revisions = Route.useLoaderData()
  const [render] = useState(() => revisionRenderer(designId))
  return (
    <section className="mx-auto flex max-w-3xl flex-col gap-6">
      <header className="flex flex-col gap-2">
        <h1 className="font-heading text-4xl font-semibold">
          {t("design.title")}
        </h1>
        <p className="text-sm text-muted-foreground">{t("design.live")}</p>
      </header>
      <DesignEditor
        draft={draft}
        render={render}
        result={(extra) =>
          extra && (
            <Approval key={extra.revision.id} revision={extra.revision} />
          )
        }
      />
      <History revisions={revisions} />
    </section>
  )
}

function Approval({ revision }: { revision: Revision }) {
  const t = useT()
  const router = useRouter()
  const [current, setCurrent] = useState(revision)
  const [error, setError] = useState<DesignErrorCode>()
  const [busy, setBusy] = useState(false)
  const approved = current.organizerApproval !== null

  async function approve() {
    setBusy(true)
    setError(undefined)
    try {
      const result = await approveRevision(current)
      if ("error" in result) setError(result.error)
      else {
        setCurrent(result)
        await router.invalidate()
      }
    } catch {
      setError("unavailable")
    } finally {
      setBusy(false)
    }
  }

  return (
    <div className="flex flex-col gap-2 rounded-lg border border-border p-4">
      <p className="text-sm">
        {t("design.revision", { seq: current.seq })} ·{" "}
        {current.templateRevisionId}
      </p>
      {current.templateCalibration === "assumed" && (
        <p className="text-xs text-muted-foreground">{t("design.assumed")}</p>
      )}
      <div className="flex flex-wrap items-center gap-3">
        <Button type="button" disabled={busy || approved} onClick={approve}>
          {t(approved ? "design.approved" : "design.approve")}
        </Button>
        {error && (
          <p role="alert" className="text-sm text-destructive">
            {t(`design.${error}`)}
          </p>
        )}
      </div>
    </div>
  )
}

function History({ revisions }: { revisions: Array<Revision> }) {
  const t = useT()
  if (revisions.length === 0) return null
  return (
    <section className="flex flex-col gap-2">
      <h2 className="font-heading text-xl font-semibold">
        {t("design.history")}
      </h2>
      <ul className="flex flex-col gap-1 text-sm">
        {revisions.map((revision) => (
          <li key={revision.id}>
            {t("design.revision", { seq: revision.seq })} ·{" "}
            {revision.templateRevisionId} ·{" "}
            {t(
              revision.organizerApproval
                ? "design.approved"
                : "design.pendingApproval"
            )}{" "}
            ·{" "}
            {t(
              revision.studioReview ? "design.reviewed" : "design.pendingReview"
            )}
          </li>
        ))}
      </ul>
    </section>
  )
}
