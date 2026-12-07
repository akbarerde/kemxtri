// Activity management for one organizer (F02-05). The organizer in the URL only names
// which membership Core checks; Core re-checks the account's grant on every request and
// answers a foreign or unknown Activity with the same refusal.

const uuid = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/

export const activityStatuses = [
  "draft",
  "published",
  "completed",
  "archived",
  "cancelled",
] as const
export type ActivityStatus = (typeof activityStatuses)[number]
export type ActivityVisibility = "private" | "public"

export type ActivitySchedule = {
  startsAt: string
  startsLocal: string
  endsAt: string | null
  endsLocal: string | null
  timeZone: string
}

export type ActivityTicket = {
  name: string
  priceIdr: number
  quantity: number
  saleStart: string
  saleEnd: string
}

export type ActivitySummary = {
  id: string
  organizerId: string
  status: ActivityStatus
  visibility: ActivityVisibility
  name: string
  description: string
  location: string
  venue: string
  schedule: ActivitySchedule | null
  media: { profile: boolean; banner: boolean }
  revision: number
}

export type ActivityDetail = ActivitySummary & {
  tickets: Array<ActivityTicket>
  can: {
    edit: boolean
    publish: boolean
    changeVisibility: boolean
    approved: boolean
  }
  publishBlockers: Array<string>
}

export class ActivityRequestError extends Error {
  readonly status: number
  /** The message key Core answered with, if it sent one. */
  readonly key: string | undefined
  constructor(status: number, key?: string) {
    super(`Activity request failed (${status})`)
    this.status = status
    this.key = key
  }
}

function bad(): never {
  throw new ActivityRequestError(502)
}

function record(value: unknown): Record<string, unknown> {
  if (typeof value !== "object" || value === null || Array.isArray(value)) bad()
  return value as Record<string, unknown>
}

function text(value: unknown): string {
  if (typeof value !== "string") bad()
  return value
}

function integer(value: unknown): number {
  if (typeof value !== "number" || !Number.isSafeInteger(value)) bad()
  return value
}

function flag(value: unknown): boolean {
  if (typeof value !== "boolean") bad()
  return value
}

function id(value: unknown): string {
  const found = text(value)
  if (!uuid.test(found)) bad()
  return found
}

function scheduleOf(value: unknown): ActivitySchedule | null {
  if (value === null) return null
  const item = record(value)
  const end = (field: string) =>
    item[field] === null ? null : text(item[field])
  return {
    startsAt: text(item.startsAt),
    startsLocal: text(item.startsLocal),
    endsAt: end("endsAt"),
    endsLocal: end("endsLocal"),
    timeZone: text(item.timeZone),
  }
}

export function parseSummary(body: unknown): ActivitySummary {
  const item = record(body)
  const status = activityStatuses.find((known) => known === item.status)
  if (!status) bad()
  if (item.visibility !== "private" && item.visibility !== "public") bad()
  const media = record(item.media)
  return {
    id: id(item.id),
    organizerId: id(item.organizerId),
    status,
    visibility: item.visibility,
    name: text(item.name),
    description: text(item.description),
    location: text(item.location),
    venue: text(item.venue),
    schedule: scheduleOf(item.schedule),
    media: { profile: flag(media.profile), banner: flag(media.banner) },
    revision: integer(item.revision),
  }
}

export function parseList(body: unknown): Array<ActivitySummary> {
  const list = record(body).activities
  if (!Array.isArray(list)) bad()
  return list.map(parseSummary)
}

export function parseDetail(body: unknown): ActivityDetail {
  const item = record(body)
  const tickets = item.tickets
  const blockers = item.publishBlockers
  if (!Array.isArray(tickets) || !Array.isArray(blockers)) bad()
  const can = record(item.can)
  return {
    ...parseSummary(body),
    tickets: tickets.map((entry) => {
      const ticket = record(entry)
      return {
        name: text(ticket.name),
        priceIdr: integer(ticket.priceIdr),
        quantity: integer(ticket.quantity),
        saleStart: text(ticket.saleStart),
        saleEnd: text(ticket.saleEnd),
      }
    }),
    can: {
      edit: flag(can.edit),
      publish: flag(can.publish),
      changeVisibility: flag(can.changeVisibility),
      approved: flag(can.approved),
    },
    publishBlockers: blockers.map(text),
  }
}

// ---- Editing -------------------------------------------------------------------------

export const defaultTimeZone = "Asia/Jakarta"

export type TicketDraft = {
  name: string
  priceIdr: string
  quantity: string
  saleStart: string
  saleEnd: string
  /** The stored instants and the wall time they showed, kept so an untouched value is sent back exactly. */
  origin?: {
    zone: string
    saleStart: [string, string]
    saleEnd: [string, string]
  }
}

export type ActivityForm = {
  name: string
  description: string
  location: string
  venue: string
  timeZone: string
  start: string
  end: string
  tickets: Array<TicketDraft>
  /** The stored schedule instants and the wall time they showed, so an untouched value goes back exactly (a DST hour the organizer settled keeps its offset). */
  origin?: {
    zone: string
    start?: [string, string]
    end?: [string, string]
  }
}

/** `2027-01-02T00:30:00` becomes the `datetime-local` value `2027-01-02T00:30`. */
export function toLocalInput(value: string | null): string {
  return value ? value.slice(0, 16) : ""
}

/** Wall time of an instant in `zone`, as a `datetime-local` value. */
export function instantInZone(instant: string, zone: string): string {
  const parts = new Intl.DateTimeFormat("en-CA", {
    timeZone: zone,
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    hourCycle: "h23",
  }).formatToParts(new Date(instant))
  const get = (type: string) =>
    parts.find((part) => part.type === type)?.value ?? ""
  return `${get("year")}-${get("month")}-${get("day")}T${get("hour")}:${get("minute")}`
}

export function formFrom(detail: ActivityDetail): ActivityForm {
  const zone = detail.schedule?.timeZone ?? defaultTimeZone
  return {
    name: detail.name,
    description: detail.description,
    location: detail.location,
    venue: detail.venue,
    timeZone: zone,
    start: toLocalInput(detail.schedule?.startsLocal ?? null),
    end: toLocalInput(detail.schedule?.endsLocal ?? null),
    origin: detail.schedule
      ? {
          zone: detail.schedule.timeZone,
          start: [
            detail.schedule.startsAt,
            toLocalInput(detail.schedule.startsLocal),
          ],
          ...(detail.schedule.endsAt
            ? {
                end: [
                  detail.schedule.endsAt,
                  toLocalInput(detail.schedule.endsLocal),
                ] as [string, string],
              }
            : {}),
        }
      : undefined,
    tickets: detail.tickets.map((ticket) => {
      const saleStart = instantInZone(ticket.saleStart, zone)
      const saleEnd = instantInZone(ticket.saleEnd, zone)
      return {
        name: ticket.name,
        priceIdr: String(ticket.priceIdr),
        quantity: String(ticket.quantity),
        saleStart,
        saleEnd,
        origin: {
          zone,
          saleStart: [ticket.saleStart, saleStart],
          saleEnd: [ticket.saleEnd, saleEnd],
        },
      }
    }),
  }
}

export type FormIssue =
  | "start"
  | "end"
  | "timeZone"
  | "ticketSchedule"
  | "ticketName"
  | "ticketPrice"
  | "ticketQuantity"
  | "ticketWindow"

const wholeNumber = /^\d{1,9}$/

/**
 * The request Core expects, or the first thing wrong with the form. A schedule needs
 * a start and a zone. An end without a start is not sent.
 */
export function requestFrom(
  form: ActivityForm,
  revision: number
): { body: Record<string, unknown> } | { issue: FormIssue } {
  const zone = form.timeZone.trim()
  if (form.end && !form.start) return { issue: "start" }
  if (form.start && !zone) return { issue: "timeZone" }
  if (form.start && form.end && form.end < form.start) return { issue: "end" }
  // Ticket sale times are wall times in the Activity's zone, so they need a schedule.
  const untouched = (field: "start" | "end") => {
    // A new zone means the organizer meant the same wall time there.
    const origin = form.origin?.zone === zone ? form.origin[field] : undefined
    return origin && origin[1] === form[field] ? origin[0] : form[field]
  }
  const schedule = form.start
    ? {
        start: untouched("start"),
        end: form.end ? untouched("end") : null,
        timeZone: zone,
      }
    : null
  if (!schedule && form.tickets.length > 0) return { issue: "ticketSchedule" }
  const tickets: Array<Record<string, unknown>> = []
  for (const ticket of form.tickets) {
    if (!ticket.name.trim()) return { issue: "ticketName" }
    if (!wholeNumber.test(ticket.priceIdr.trim()))
      return { issue: "ticketPrice" }
    if (!wholeNumber.test(ticket.quantity.trim())) {
      return { issue: "ticketQuantity" }
    }
    if (
      !ticket.saleStart ||
      !ticket.saleEnd ||
      ticket.saleEnd <= ticket.saleStart
    ) {
      return { issue: "ticketWindow" }
    }
    const pick = (field: "saleStart" | "saleEnd") => {
      const origin =
        ticket.origin?.zone === zone ? ticket.origin[field] : undefined
      return origin && origin[1] === ticket[field] ? origin[0] : ticket[field]
    }
    tickets.push({
      name: ticket.name,
      priceIdr: Number(ticket.priceIdr),
      quantity: Number(ticket.quantity),
      saleStart: pick("saleStart"),
      saleEnd: pick("saleEnd"),
    })
  }
  return {
    body: {
      revision,
      name: form.name,
      description: form.description,
      location: form.location,
      venue: form.venue,
      schedule,
      tickets,
    },
  }
}

// ---- Requests ------------------------------------------------------------------------

function base(organizerId: string) {
  if (!uuid.test(organizerId)) throw new ActivityRequestError(404)
  return `/api/v1/organizers/${organizerId}/activities`
}

async function failure(response: Response): Promise<never> {
  let key: string | undefined
  try {
    const body: unknown = await response.json()
    const found = (body as { key?: unknown }).key
    if (typeof found === "string") key = found
  } catch {
    // An answer without a body keeps only its status.
  }
  throw new ActivityRequestError(response.status, key)
}

async function call(
  send: typeof fetch,
  path: string,
  init: RequestInit = {}
): Promise<Response> {
  const response = await send(path, {
    credentials: "same-origin",
    redirect: "error",
    ...init,
  })
  if (!response.ok) await failure(response)
  return response
}

const jsonHeaders = { "Content-Type": "application/json" }

export async function listActivities(
  organizerId: string,
  send: typeof fetch = fetch
) {
  return parseList(await (await call(send, base(organizerId))).json())
}

export async function getActivity(
  organizerId: string,
  activityId: string,
  send: typeof fetch = fetch
) {
  if (!uuid.test(activityId)) throw new ActivityRequestError(404)
  const response = await call(send, `${base(organizerId)}/${activityId}`)
  return parseDetail(await response.json())
}

/** Reuse one key until the request succeeds, so a retry opens no second draft. */
export async function createActivity(
  organizerId: string,
  name: string,
  idempotencyKey: string,
  send: typeof fetch = fetch
) {
  const response = await call(send, base(organizerId), {
    method: "POST",
    headers: { ...jsonHeaders, "Idempotency-Key": idempotencyKey },
    body: JSON.stringify({ name }),
  })
  return id(record(await response.json()).id)
}

export async function saveActivity(
  organizerId: string,
  activityId: string,
  body: Record<string, unknown>,
  send: typeof fetch = fetch
) {
  const response = await call(send, `${base(organizerId)}/${activityId}`, {
    method: "PUT",
    headers: jsonHeaders,
    body: JSON.stringify(body),
  })
  return parseDetail(await response.json())
}

export async function publishActivity(
  organizerId: string,
  activityId: string,
  visibility: ActivityVisibility,
  revision: number,
  send: typeof fetch = fetch
) {
  const response = await call(
    send,
    `${base(organizerId)}/${activityId}/publish`,
    {
      method: "POST",
      headers: jsonHeaders,
      body: JSON.stringify({ visibility, revision }),
    }
  )
  return parseDetail(await response.json())
}

export async function changeVisibility(
  organizerId: string,
  activityId: string,
  visibility: ActivityVisibility,
  send: typeof fetch = fetch
) {
  const response = await call(
    send,
    `${base(organizerId)}/${activityId}/visibility`,
    {
      method: "PUT",
      headers: jsonHeaders,
      body: JSON.stringify({ visibility }),
    }
  )
  return parseDetail(await response.json())
}

export type MediaKind = "profile" | "banner"
export const mediaTypes = ["image/png", "image/jpeg", "image/webp"] as const
export const maxMediaBytes = 2 * 1024 * 1024

export function mediaUrl(
  organizerId: string,
  activityId: string,
  kind: MediaKind
) {
  return `${base(organizerId)}/${activityId}/media/${kind}`
}

export async function uploadMedia(
  organizerId: string,
  activityId: string,
  kind: MediaKind,
  file: Blob,
  send: typeof fetch = fetch
) {
  await call(send, mediaUrl(organizerId, activityId, kind), {
    method: "PUT",
    headers: { "Content-Type": file.type },
    body: file,
  })
}

export async function removeMedia(
  organizerId: string,
  activityId: string,
  kind: MediaKind,
  send: typeof fetch = fetch
) {
  await call(send, mediaUrl(organizerId, activityId, kind), {
    method: "DELETE",
  })
}

/** A key kept until the create succeeds. */
export function operationKey(create: () => string = () => crypto.randomUUID()) {
  let pending: string | undefined
  return {
    key() {
      pending ??= create()
      return pending
    },
    done() {
      pending = undefined
    },
  }
}

/** Whether a context may open the Activity pages. */
export function canManageActivities(permissions: ReadonlyArray<string>) {
  return permissions.includes("activities.read")
}
