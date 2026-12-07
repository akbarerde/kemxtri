import { useEffect, useState } from "react"
import { buttonVariants } from "@kemxtri/ui/components/button"
import { Badge } from "@kemxtri/ui/components/badge"
import { Shell } from "./app"
import {
  PublicActivityError,
  formatMoment,
  formatPrice,
  getActivity,
  listActivities,
  mediaUrl,
} from "./activities-api"
import type { PublicActivity } from "./activities-api"
import { translate } from "./i18n"
import type { Language, MessageKey } from "./i18n"

type Load<T> =
  | { state: "loading" }
  | { state: "ready"; value: T }
  | { state: "missing" }
  | { state: "failed" }

function useLoad<T>(load: (signal: AbortSignal) => Promise<T>, deps: string) {
  const [result, setResult] = useState<Load<T>>({ state: "loading" })
  useEffect(() => {
    const controller = new AbortController()
    setResult({ state: "loading" })
    load(controller.signal)
      .then((value) => setResult({ state: "ready", value }))
      .catch((error: unknown) => {
        if (controller.signal.aborted) return
        setResult({
          state:
            error instanceof PublicActivityError && error.status === 404
              ? "missing"
              : "failed",
        })
      })
    return () => controller.abort()
  }, [deps])
  return result
}

function locale(language: Language) {
  return language === "en" ? "en-ID" : "id-ID"
}

function Moment({
  activity,
  language,
}: {
  activity: PublicActivity
  language: Language
}) {
  const { startsAt, endsAt, timeZone } = activity.schedule
  const place = locale(language)
  return (
    <>
      <time dateTime={startsAt}>{formatMoment(startsAt, timeZone, place)}</time>
      {endsAt && (
        <>
          {" – "}
          <time dateTime={endsAt}>{formatMoment(endsAt, timeZone, place)}</time>
        </>
      )}
    </>
  )
}

export function ActivityListPage() {
  return <Shell>{(language) => <List language={language} />}</Shell>
}

function List({ language }: { language: Language }) {
  const t = (key: MessageKey, params?: Record<string, string>) =>
    translate(language, key, params)
  const result = useLoad((signal) => listActivities(fetch, signal), "list")
  return (
    <section className="flex flex-col gap-6" aria-labelledby="events-title">
      <header className="flex flex-col gap-2">
        <h1
          id="events-title"
          className="font-heading text-4xl font-semibold tracking-tight"
        >
          {t("activities.title")}
        </h1>
        <p className="text-muted-foreground">{t("activities.intro")}</p>
      </header>
      {result.state === "loading" && (
        <p role="status" className="text-sm text-muted-foreground">
          …
        </p>
      )}
      {(result.state === "failed" || result.state === "missing") && (
        <p role="alert">{t("activities.loadFailed")}</p>
      )}
      {result.state === "ready" && result.value.length === 0 && (
        <p>{t("activities.empty")}</p>
      )}
      {result.state === "ready" && result.value.length > 0 && (
        <ul className="grid gap-4 sm:grid-cols-2">
          {result.value.map((activity) => (
            <li
              key={activity.id}
              className="flex flex-col gap-2 rounded-lg border border-border p-4"
            >
              {activity.media.banner && (
                <img
                  src={mediaUrl(activity.id, "banner")}
                  alt={t("activities.banner", { name: activity.name })}
                  className="aspect-[3/1] w-full rounded-md object-cover"
                />
              )}
              <h2 className="font-heading text-xl font-semibold">
                {activity.name}
              </h2>
              <p className="text-sm text-muted-foreground">
                <Moment activity={activity} language={language} />
              </p>
              {activity.location && (
                <p className="text-sm">{activity.location}</p>
              )}
              <div>
                <a
                  href={`/activities/${activity.id}`}
                  className={buttonVariants({ variant: "outline" })}
                >
                  {t("activities.open")}
                  <span className="sr-only"> — {activity.name}</span>
                </a>
              </div>
            </li>
          ))}
        </ul>
      )}
    </section>
  )
}

export function ActivityDetailPage({ id }: { id: string }) {
  return <Shell>{(language) => <Detail id={id} language={language} />}</Shell>
}

function Detail({ id, language }: { id: string; language: Language }) {
  const t = (key: MessageKey, params?: Record<string, string>) =>
    translate(language, key, params)
  const result = useLoad((signal) => getActivity(id, fetch, signal), id)
  const place = locale(language)
  return (
    <section className="flex max-w-3xl flex-col gap-6">
      <a href="/activities" className="text-sm underline">
        {t("activities.back")}
      </a>
      {result.state === "loading" && (
        <p role="status" className="text-sm text-muted-foreground">
          …
        </p>
      )}
      {result.state === "missing" && (
        <p role="alert">{t("activities.notFound")}</p>
      )}
      {result.state === "failed" && (
        <p role="alert">{t("activities.loadFailed")}</p>
      )}
      {result.state === "ready" && (
        <article className="flex flex-col gap-5">
          {result.value.media.banner && (
            <img
              src={mediaUrl(result.value.id, "banner")}
              alt={t("activities.banner", { name: result.value.name })}
              className="aspect-[3/1] w-full rounded-lg object-cover"
            />
          )}
          <header className="flex items-center gap-4">
            {result.value.media.profile && (
              <img
                src={mediaUrl(result.value.id, "profile")}
                alt={t("activities.photo", { name: result.value.name })}
                className="size-16 rounded-full object-cover"
              />
            )}
            <h1 className="font-heading text-4xl font-semibold tracking-tight">
              {result.value.name}
            </h1>
          </header>
          <dl className="grid gap-3 text-sm sm:grid-cols-[8rem_1fr]">
            <dt className="font-medium">{t("activities.when")}</dt>
            <dd>
              <Moment activity={result.value} language={language} />
            </dd>
            {(result.value.venue || result.value.location) && (
              <>
                <dt className="font-medium">{t("activities.where")}</dt>
                <dd>
                  {[result.value.venue, result.value.location]
                    .filter(Boolean)
                    .join(", ")}
                </dd>
              </>
            )}
          </dl>
          {result.value.description && (
            <p className="text-pretty whitespace-pre-line">
              {result.value.description}
            </p>
          )}
          <section
            aria-labelledby="tickets-title"
            className="flex flex-col gap-3"
          >
            <h2
              id="tickets-title"
              className="font-heading text-xl font-semibold"
            >
              {t("activities.tickets")}
            </h2>
            <ul className="flex flex-col gap-2">
              {result.value.tickets.map((ticket) => (
                <li
                  key={`${ticket.name}-${ticket.saleStart}`}
                  className="flex flex-wrap items-center justify-between gap-2 rounded-md border border-border p-3"
                >
                  <span className="flex flex-col">
                    <span className="font-medium">{ticket.name}</span>
                    <span className="text-xs text-muted-foreground">
                      {ticket.onSale
                        ? t("activities.closesAt", {
                            time: formatMoment(
                              ticket.saleEnd,
                              result.value.schedule.timeZone,
                              place
                            ),
                          })
                        : t("activities.opensAt", {
                            time: formatMoment(
                              ticket.saleStart,
                              result.value.schedule.timeZone,
                              place
                            ),
                          })}
                    </span>
                  </span>
                  <span className="flex items-center gap-2">
                    {ticket.onSale && (
                      <Badge variant="outline">{t("activities.onSale")}</Badge>
                    )}
                    <span className="font-medium">
                      {ticket.priceIdr === 0
                        ? t("activities.free")
                        : formatPrice(ticket.priceIdr, place)}
                    </span>
                  </span>
                </li>
              ))}
            </ul>
            <p className="text-sm text-muted-foreground">
              {t("activities.checkout")}
            </p>
          </section>
        </article>
      )}
    </section>
  )
}
