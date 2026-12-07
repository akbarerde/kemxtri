import { Link, useNavigate } from "@tanstack/react-router"
import { useRef, useState } from "react"
import type { FormEvent } from "react"
import { Alert, AlertDescription } from "@kemxtri/ui/components/alert"
import { Badge } from "@kemxtri/ui/components/badge"
import { Button, buttonVariants } from "@kemxtri/ui/components/button"
import { Field, FieldLabel } from "@kemxtri/ui/components/field"
import { Input } from "@kemxtri/ui/components/input"
import { createActivity, operationKey } from "@/lib/activities"
import type { ActivitySummary } from "@/lib/activities"
import { activityErrorKey } from "@/lib/activity-errors"
import { useT } from "@/lib/i18n"

export function ActivitiesPage({
  organizerId,
  activities,
}: {
  organizerId: string
  activities: ReadonlyArray<ActivitySummary>
}) {
  const t = useT()
  const navigate = useNavigate()
  const key = useRef(operationKey())
  const [name, setName] = useState("")
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<ReturnType<typeof activityErrorKey>>()

  async function submit(event: FormEvent) {
    event.preventDefault()
    setBusy(true)
    setError(undefined)
    try {
      const id = await createActivity(organizerId, name, key.current.key())
      key.current.done()
      await navigate({
        to: "/activities/$organizerId/$activityId",
        params: { organizerId, activityId: id },
      })
    } catch (failure) {
      setError(activityErrorKey(failure))
    } finally {
      setBusy(false)
    }
  }

  return (
    <section className="flex max-w-3xl flex-col gap-6">
      <header className="flex flex-col gap-2">
        <h1 className="font-heading text-4xl font-semibold">
          {t("activities.title")}
        </h1>
        <p className="text-sm text-muted-foreground">{t("activities.intro")}</p>
      </header>
      <form
        onSubmit={submit}
        className="flex flex-wrap items-end gap-3"
        aria-labelledby="new-activity"
      >
        <h2 id="new-activity" className="sr-only">
          {t("activities.newTitle")}
        </h2>
        <Field className="min-w-60 flex-1">
          <FieldLabel htmlFor="activity-name">
            {t("activities.name")}
          </FieldLabel>
          <Input
            id="activity-name"
            value={name}
            maxLength={120}
            onChange={(event) => setName(event.target.value)}
          />
        </Field>
        <Button type="submit" disabled={busy}>
          {t("activities.create")}
        </Button>
      </form>
      {error && (
        <Alert variant="destructive">
          <AlertDescription role="alert">{t(error)}</AlertDescription>
        </Alert>
      )}
      {activities.length === 0 ? (
        <p className="text-sm text-muted-foreground">{t("activities.empty")}</p>
      ) : (
        <ul className="flex flex-col gap-3">
          {activities.map((activity) => (
            <li
              key={activity.id}
              className="flex flex-wrap items-center justify-between gap-3 rounded-md border p-3"
            >
              <div className="flex flex-col gap-1 text-sm">
                <span className="font-medium">
                  {activity.name || t("activities.untitled")}
                </span>
                <span className="text-muted-foreground">
                  {activity.schedule
                    ? `${activity.schedule.startsLocal.replace("T", " ").slice(0, 16)} · ${activity.schedule.timeZone}`
                    : t("activities.noSchedule")}
                </span>
                <span className="flex gap-2">
                  <Badge variant="outline">
                    {t(`activities.status.${activity.status}`)}
                  </Badge>
                  <Badge variant="outline">
                    {t(`activities.visibility.${activity.visibility}`)}
                  </Badge>
                </span>
              </div>
              <Link
                to="/activities/$organizerId/$activityId"
                params={{ organizerId, activityId: activity.id }}
                className={buttonVariants({ variant: "outline" })}
              >
                {t("activities.open")}
              </Link>
            </li>
          ))}
        </ul>
      )}
    </section>
  )
}
