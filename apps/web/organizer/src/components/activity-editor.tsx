import { Link } from "@tanstack/react-router"
import { useId, useState } from "react"
import type { FormEvent } from "react"
import { Alert, AlertDescription } from "@kemxtri/ui/components/alert"
import { Badge } from "@kemxtri/ui/components/badge"
import { Button, buttonVariants } from "@kemxtri/ui/components/button"
import {
  Field,
  FieldDescription,
  FieldGroup,
  FieldLabel,
  FieldLegend,
  FieldSet,
} from "@kemxtri/ui/components/field"
import { Input } from "@kemxtri/ui/components/input"
import { Textarea } from "@kemxtri/ui/components/textarea"
import {
  changeVisibility,
  defaultTimeZone,
  formFrom,
  maxMediaBytes,
  mediaTypes,
  mediaUrl,
  publishActivity,
  removeMedia,
  requestFrom,
  saveActivity,
  uploadMedia,
} from "@/lib/activities"
import type {
  ActivityDetail,
  ActivityForm,
  MediaKind,
  TicketDraft,
} from "@/lib/activities"
import { activityErrorKey } from "@/lib/activity-errors"
import { useT } from "@/lib/i18n"
import type { MessageKey } from "@/lib/i18n/en"

type Notice = { kind: "ok" | "error"; key: MessageKey }

const emptyTicket: TicketDraft = {
  name: "",
  priceIdr: "0",
  quantity: "100",
  saleStart: "",
  saleEnd: "",
}

export function ActivityEditor({
  organizerId,
  initial,
}: {
  organizerId: string
  initial: ActivityDetail
}) {
  const t = useT()
  const [detail, setDetail] = useState(initial)
  const [form, setForm] = useState<ActivityForm>(() => formFrom(initial))
  const [busy, setBusy] = useState(false)
  const [notice, setNotice] = useState<Notice>()
  const [mediaVersion, setMediaVersion] = useState(0)
  const [listed, setListed] = useState(true)
  const id = useId()
  const editable = detail.can.edit

  function update(patch: Partial<ActivityForm>) {
    setForm((current) => ({ ...current, ...patch }))
  }

  function updateTicket(index: number, patch: Partial<TicketDraft>) {
    setForm((current) => ({
      ...current,
      tickets: current.tickets.map((ticket, at) =>
        at === index ? { ...ticket, ...patch } : ticket
      ),
    }))
  }

  /** Runs one request, shows its outcome, and keeps the form on a failure. */
  async function act(work: () => Promise<void>, success: MessageKey) {
    setBusy(true)
    setNotice(undefined)
    try {
      await work()
      setNotice({ kind: "ok", key: success })
    } catch (error) {
      setNotice({ kind: "error", key: activityErrorKey(error) })
    } finally {
      setBusy(false)
    }
  }

  function accept(next: ActivityDetail) {
    setDetail(next)
    setForm(formFrom(next))
  }

  function submit(event: FormEvent) {
    event.preventDefault()
    const request = requestFrom(form, detail.revision)
    if ("issue" in request) {
      setNotice({ kind: "error", key: `activities.issue.${request.issue}` })
      return
    }
    void act(
      async () =>
        accept(await saveActivity(organizerId, detail.id, request.body)),
      "activities.saved"
    )
  }

  function publish() {
    void act(
      async () =>
        accept(
          await publishActivity(
            organizerId,
            detail.id,
            listed ? "public" : "private",
            detail.revision
          )
        ),
      "activities.published"
    )
  }

  function list(visibility: "public" | "private") {
    void act(
      async () =>
        accept(await changeVisibility(organizerId, detail.id, visibility)),
      "activities.listingChanged"
    )
  }

  async function reloadMedia(work: () => Promise<void>) {
    await act(async () => {
      await work()
      setMediaVersion((version) => version + 1)
    }, "activities.saved")
  }

  const blocked = detail.publishBlockers.map((key) =>
    key.replace("error.activities.", "activities.error.")
  )

  return (
    <section className="flex max-w-3xl flex-col gap-6">
      <header className="flex flex-col gap-2">
        <Link
          to="/activities/$organizerId"
          params={{ organizerId }}
          className="text-sm underline"
        >
          {t("activities.back")}
        </Link>
        <h1 className="font-heading text-4xl font-semibold">
          {detail.name || t("activities.untitled")}
        </h1>
        <p className="flex flex-wrap gap-2">
          <Badge variant="outline">
            {t(`activities.status.${detail.status}`)}
          </Badge>
          <Badge variant="outline">
            {t(`activities.visibility.${detail.visibility}`)}
          </Badge>
        </p>
        <p className="text-sm text-muted-foreground">
          {detail.can.approved
            ? t("activities.approvedNote")
            : t("activities.reviewNote")}
        </p>
        {!editable && (
          <p className="text-sm text-muted-foreground">
            {t("activities.readOnly")}
          </p>
        )}
      </header>

      <div aria-live="polite">
        {notice && (
          <Alert variant={notice.kind === "error" ? "destructive" : "default"}>
            <AlertDescription
              role={notice.kind === "error" ? "alert" : "status"}
            >
              {t(notice.key)}
            </AlertDescription>
          </Alert>
        )}
      </div>

      <form onSubmit={submit} className="flex flex-col gap-8">
        <FieldSet disabled={!editable || busy}>
          <FieldLegend>{t("activities.details")}</FieldLegend>
          <FieldGroup>
            <Field>
              <FieldLabel htmlFor={`${id}-name`}>
                {t("activities.name")}
              </FieldLabel>
              <Input
                id={`${id}-name`}
                value={form.name}
                maxLength={120}
                onChange={(event) => update({ name: event.target.value })}
              />
            </Field>
            <Field>
              <FieldLabel htmlFor={`${id}-description`}>
                {t("activities.description")}
              </FieldLabel>
              <Textarea
                id={`${id}-description`}
                value={form.description}
                maxLength={4000}
                rows={5}
                onChange={(event) =>
                  update({ description: event.target.value })
                }
              />
            </Field>
            <Field>
              <FieldLabel htmlFor={`${id}-location`}>
                {t("activities.location")}
              </FieldLabel>
              <Input
                id={`${id}-location`}
                value={form.location}
                maxLength={240}
                onChange={(event) => update({ location: event.target.value })}
              />
            </Field>
            <Field>
              <FieldLabel htmlFor={`${id}-venue`}>
                {t("activities.venue")}
              </FieldLabel>
              <Input
                id={`${id}-venue`}
                value={form.venue}
                maxLength={240}
                onChange={(event) => update({ venue: event.target.value })}
              />
            </Field>
          </FieldGroup>
        </FieldSet>

        <FieldSet disabled={!editable || busy}>
          <FieldLegend>{t("activities.schedule")}</FieldLegend>
          <FieldDescription>{t("activities.scheduleHelp")}</FieldDescription>
          <FieldGroup>
            <Field>
              <FieldLabel htmlFor={`${id}-zone`}>
                {t("activities.timeZone")}
              </FieldLabel>
              <Input
                id={`${id}-zone`}
                value={form.timeZone}
                placeholder={defaultTimeZone}
                maxLength={128}
                onChange={(event) => update({ timeZone: event.target.value })}
              />
            </Field>
            <Field>
              <FieldLabel htmlFor={`${id}-start`}>
                {t("activities.start")}
              </FieldLabel>
              <Input
                id={`${id}-start`}
                type="datetime-local"
                value={form.start}
                onChange={(event) => update({ start: event.target.value })}
              />
            </Field>
            <Field>
              <FieldLabel htmlFor={`${id}-end`}>
                {t("activities.end")}
              </FieldLabel>
              <Input
                id={`${id}-end`}
                type="datetime-local"
                value={form.end}
                onChange={(event) => update({ end: event.target.value })}
              />
            </Field>
            {detail.schedule && (
              <p className="text-sm text-muted-foreground">
                {t("activities.utcShown", {
                  instant: detail.schedule.startsAt,
                })}
              </p>
            )}
          </FieldGroup>
        </FieldSet>

        <FieldSet disabled={!editable || busy}>
          <FieldLegend>{t("activities.tickets")}</FieldLegend>
          <FieldDescription>{t("activities.ticketsHelp")}</FieldDescription>
          {form.tickets.length === 0 && (
            <p className="text-sm text-muted-foreground">
              {t("activities.ticketsNone")}
            </p>
          )}
          {form.tickets.map((ticket, index) => (
            <FieldGroup
              // The list has no stable identity beyond its order.
              key={index}
              className="rounded-md border p-3"
            >
              <Field>
                <FieldLabel htmlFor={`${id}-t${index}-name`}>
                  {t("activities.ticketName")}
                </FieldLabel>
                <Input
                  id={`${id}-t${index}-name`}
                  value={ticket.name}
                  maxLength={80}
                  onChange={(event) =>
                    updateTicket(index, { name: event.target.value })
                  }
                />
              </Field>
              <Field>
                <FieldLabel htmlFor={`${id}-t${index}-price`}>
                  {t("activities.ticketPrice")}
                </FieldLabel>
                <Input
                  id={`${id}-t${index}-price`}
                  inputMode="numeric"
                  value={ticket.priceIdr}
                  onChange={(event) =>
                    updateTicket(index, { priceIdr: event.target.value })
                  }
                />
              </Field>
              <Field>
                <FieldLabel htmlFor={`${id}-t${index}-qty`}>
                  {t("activities.ticketQuantity")}
                </FieldLabel>
                <Input
                  id={`${id}-t${index}-qty`}
                  inputMode="numeric"
                  value={ticket.quantity}
                  onChange={(event) =>
                    updateTicket(index, { quantity: event.target.value })
                  }
                />
              </Field>
              <Field>
                <FieldLabel htmlFor={`${id}-t${index}-open`}>
                  {t("activities.saleStart")}
                </FieldLabel>
                <Input
                  id={`${id}-t${index}-open`}
                  type="datetime-local"
                  value={ticket.saleStart}
                  onChange={(event) =>
                    updateTicket(index, { saleStart: event.target.value })
                  }
                />
              </Field>
              <Field>
                <FieldLabel htmlFor={`${id}-t${index}-close`}>
                  {t("activities.saleEnd")}
                </FieldLabel>
                <Input
                  id={`${id}-t${index}-close`}
                  type="datetime-local"
                  value={ticket.saleEnd}
                  onChange={(event) =>
                    updateTicket(index, { saleEnd: event.target.value })
                  }
                />
              </Field>
              <Button
                type="button"
                variant="outline"
                onClick={() =>
                  update({
                    tickets: form.tickets.filter((_, at) => at !== index),
                  })
                }
              >
                {t("activities.removeTicket", { number: index + 1 })}
              </Button>
            </FieldGroup>
          ))}
          {form.tickets.length < 20 && (
            <Button
              type="button"
              variant="outline"
              onClick={() =>
                update({ tickets: [...form.tickets, { ...emptyTicket }] })
              }
            >
              {t("activities.addTicket")}
            </Button>
          )}
        </FieldSet>

        {editable && (
          <div>
            <Button type="submit" disabled={busy}>
              {t("activities.save")}
            </Button>
          </div>
        )}
      </form>

      <fieldset className="flex flex-col gap-3" disabled={busy}>
        <legend className="font-heading text-xl font-semibold">
          {t("activities.media")}
        </legend>
        <p className="text-sm text-muted-foreground">
          {t("activities.mediaHelp")}
        </p>
        {(["profile", "banner"] as const).map((kind) => (
          <MediaRow
            key={kind}
            kind={kind}
            label={t(`activities.${kind}`)}
            present={detail.media[kind]}
            editable={editable}
            src={`${mediaUrl(organizerId, detail.id, kind)}?v=${mediaVersion}`}
            onUpload={(file) =>
              file.size > maxMediaBytes
                ? setNotice({
                    kind: "error",
                    key: "activities.error.mediaUnsupported",
                  })
                : reloadMedia(async () => {
                    await uploadMedia(organizerId, detail.id, kind, file)
                    setDetail((current) => ({
                      ...current,
                      media: { ...current.media, [kind]: true },
                    }))
                  })
            }
            onRemove={() =>
              reloadMedia(async () => {
                await removeMedia(organizerId, detail.id, kind)
                setDetail((current) => ({
                  ...current,
                  media: { ...current.media, [kind]: false },
                }))
              })
            }
          />
        ))}
      </fieldset>

      <section className="flex flex-col gap-2" aria-labelledby={`${id}-wb`}>
        <h2 id={`${id}-wb`} className="font-heading text-xl font-semibold">
          {t("activities.wristbands")}
        </h2>
        <p className="text-sm text-muted-foreground">
          {t("activities.wristbandsHelp")}
        </p>
        <div>
          <Link
            to="/designs/new"
            search={{
              organizerId,
              activityId: detail.id,
              variantId: "paper-art",
            }}
            className={buttonVariants({ variant: "outline" })}
          >
            {t("activities.designWristband")}
          </Link>
        </div>
      </section>

      <section className="flex flex-col gap-3" aria-labelledby={`${id}-pub`}>
        <h2 id={`${id}-pub`} className="font-heading text-xl font-semibold">
          {t("activities.publication")}
        </h2>
        {detail.status === "draft" ? (
          <>
            {blocked.length > 0 && (
              <ul className="list-disc pl-5 text-sm text-muted-foreground">
                {blocked.map((key) => (
                  <li key={key}>{t(key as MessageKey)}</li>
                ))}
              </ul>
            )}
            <label className="flex items-center gap-2 text-sm">
              <input
                type="checkbox"
                checked={listed}
                onChange={(event) => setListed(event.target.checked)}
              />
              {t("activities.publishVisibility")}
            </label>
            <div>
              <Button
                type="button"
                disabled={busy || !detail.can.publish}
                onClick={publish}
              >
                {t("activities.publish")}
              </Button>
            </div>
            {!detail.can.publish && blocked.length === 0 && (
              <p className="text-sm text-muted-foreground">
                {t("activities.cantPublish")}
              </p>
            )}
          </>
        ) : (
          <div>
            <Button
              type="button"
              variant="outline"
              disabled={busy || !detail.can.changeVisibility}
              onClick={() =>
                list(detail.visibility === "public" ? "private" : "public")
              }
            >
              {detail.visibility === "public"
                ? t("activities.setPrivate")
                : t("activities.setPublic")}
            </Button>
          </div>
        )}
      </section>
    </section>
  )
}

function MediaRow({
  kind,
  label,
  present,
  editable,
  src,
  onUpload,
  onRemove,
}: {
  kind: MediaKind
  label: string
  present: boolean
  editable: boolean
  src: string
  onUpload: (file: File) => void | Promise<void>
  onRemove: () => void | Promise<void>
}) {
  const t = useT()
  const inputId = useId()
  return (
    <div className="flex flex-wrap items-center gap-3">
      <span className="w-32 text-sm font-medium">{label}</span>
      {present ? (
        <img
          src={src}
          alt={t("activities.mediaAlt", { kind: label })}
          className="h-16 w-24 rounded-md border object-cover"
        />
      ) : (
        <span className="text-sm text-muted-foreground">
          {t("activities.mediaNone")}
        </span>
      )}
      {editable && (
        <>
          <input
            id={inputId}
            data-kind={kind}
            type="file"
            className="peer sr-only"
            accept={mediaTypes.join(",")}
            onChange={(event) => {
              const file = event.target.files?.[0]
              event.target.value = ""
              if (file) onUpload(file)
            }}
          />
          <label
            htmlFor={inputId}
            className={`${buttonVariants({ variant: "outline" })} peer-focus-visible:border-ring peer-focus-visible:ring-3 peer-focus-visible:ring-ring/50`}
          >
            {t("activities.upload")}
            <span className="sr-only"> {label}</span>
          </label>
          {present && (
            <Button type="button" variant="outline" onClick={onRemove}>
              {t("activities.remove")}
              <span className="sr-only"> {label}</span>
            </Button>
          )}
        </>
      )}
    </div>
  )
}
