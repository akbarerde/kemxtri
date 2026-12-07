import { Link, useRouter } from "@tanstack/react-router"
import { useRef, useState } from "react"
import { Button, buttonVariants } from "@kemxtri/ui/components/button"
import { canManageActivities } from "@/lib/activities"
import { useT } from "@/lib/i18n"
import { operationKeys, startOrganizer } from "@/lib/organizers"
import type { OrganizerContext, OrganizerKind } from "@/lib/organizers"

const kinds: Array<OrganizerKind> = ["personal", "organization"]

/**
 * The organizers this account belongs to, and the way to open another one. The
 * selection is the `organizer` search parameter, so it is explicit in the URL and
 * Core still decides what the account may do there.
 */
export function OrganizerSwitcher({
  contexts,
  selected,
  unknownRequested = false,
}: {
  contexts: ReadonlyArray<OrganizerContext>
  selected?: OrganizerContext
  unknownRequested?: boolean
}) {
  const t = useT()
  const router = useRouter()
  const keys = useRef(operationKeys())
  const [busy, setBusy] = useState<OrganizerKind>()
  const [status, setStatus] = useState<"started" | "failed">()

  async function start(kind: OrganizerKind) {
    setBusy(kind)
    setStatus(undefined)
    try {
      const draft = await startOrganizer(kind, keys.current.keyFor(kind))
      keys.current.done(kind)
      setStatus("started")
      await router.navigate({
        to: "/account",
        search: { organizer: draft.organizerId },
      })
      await router.invalidate()
    } catch {
      setStatus("failed")
    } finally {
      setBusy(undefined)
    }
  }

  return (
    <section
      aria-labelledby="organizers-title"
      className="flex flex-col gap-4 border-b pb-6"
    >
      <h2 id="organizers-title" className="font-heading text-2xl font-semibold">
        {t("organizers.title")}
      </h2>
      {unknownRequested && (
        <p role="alert" className="text-sm text-destructive">
          {t("organizers.notFound")}
        </p>
      )}
      {contexts.length === 0 ? (
        <p className="text-sm text-muted-foreground">{t("organizers.empty")}</p>
      ) : (
        <ul className="flex flex-col gap-3">
          {contexts.map((context) => {
            const chosen = context.organizerId === selected?.organizerId
            return (
              <li
                key={context.organizerId}
                className="flex flex-wrap items-center justify-between gap-3 rounded-md border p-3"
              >
                <div className="flex flex-col gap-1 text-sm">
                  <span className="font-medium">
                    {context.kind
                      ? t(`organizers.${context.kind}`)
                      : t("organizers.unknownKind")}
                  </span>
                  <span className="text-muted-foreground">
                    {t(`organizers.role.${context.role}`)} ·{" "}
                    {context.status
                      ? t(`organizers.status.${context.status}`)
                      : t("organizers.noApplication")}
                  </span>
                </div>
                {context.applicationId &&
                  context.permissions.includes(
                    "organizers.applications.read"
                  ) && (
                    <Link
                      to="/applications/$organizerId"
                      params={{ organizerId: context.organizerId }}
                      className={buttonVariants({ variant: "outline" })}
                    >
                      {t("organizers.openApplication")}
                    </Link>
                  )}
                {canManageActivities(context.permissions) && (
                  <Link
                    to="/activities/$organizerId"
                    params={{ organizerId: context.organizerId }}
                    className={buttonVariants({ variant: "outline" })}
                  >
                    {t("activities.manage")}
                  </Link>
                )}
                {chosen ? (
                  <span role="status" className="text-sm font-medium">
                    {t("organizers.selected")}
                  </span>
                ) : (
                  <Link
                    to="/account"
                    search={{ organizer: context.organizerId }}
                    className={buttonVariants({ variant: "outline" })}
                  >
                    {t("organizers.select")}
                  </Link>
                )}
              </li>
            )
          })}
        </ul>
      )}
      <div className="flex flex-col items-start gap-2">
        <h3 className="font-medium">{t("organizers.startTitle")}</h3>
        <p className="text-sm text-muted-foreground">
          {t("organizers.startHelp")}
        </p>
        <div className="flex flex-wrap gap-3">
          {kinds.map((kind) => (
            <Button
              key={kind}
              variant="outline"
              disabled={busy !== undefined}
              onClick={() => void start(kind)}
            >
              {t(
                kind === "personal"
                  ? "organizers.startPersonal"
                  : "organizers.startOrganization"
              )}
            </Button>
          ))}
        </div>
        {status === "started" && (
          <p role="status" className="text-sm">
            {t("organizers.started")}
          </p>
        )}
        {status === "failed" && (
          <p role="alert" className="text-sm text-destructive">
            {t("organizers.startFailed")}
          </p>
        )}
      </div>
    </section>
  )
}
