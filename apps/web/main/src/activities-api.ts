// Public Activity pages (F02-05). Core answers only for an Activity that is published,
// listed and has a ticket on sale; anything else is a plain 404 with no detail.

const uuid = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/

export type PublicSchedule = {
  startsAt: string
  startsLocal: string
  endsAt: string | null
  endsLocal: string | null
  timeZone: string
}

export type PublicTicket = {
  name: string
  priceIdr: number
  saleStart: string
  saleEnd: string
  onSale: boolean
}

export type PublicActivity = {
  id: string
  name: string
  description: string
  location: string
  venue: string
  schedule: PublicSchedule
  media: { profile: boolean; banner: boolean }
  tickets: Array<PublicTicket>
}

export class PublicActivityError extends Error {
  readonly status: number
  constructor(status: number) {
    super(`Activity request failed (${status})`)
    this.status = status
  }
}

function bad(): never {
  throw new PublicActivityError(502)
}

function record(value: unknown): Record<string, unknown> {
  if (typeof value !== "object" || value === null || Array.isArray(value)) bad()
  return value as Record<string, unknown>
}

function text(value: unknown): string {
  if (typeof value !== "string") bad()
  return value
}

function flag(value: unknown): boolean {
  if (typeof value !== "boolean") bad()
  return value
}

export function parseActivity(body: unknown): PublicActivity {
  const item = record(body)
  const id = text(item.id)
  if (!uuid.test(id)) bad()
  const schedule = record(item.schedule)
  const media = record(item.media)
  if (!Array.isArray(item.tickets)) bad()
  const nullable = (value: unknown) => (value === null ? null : text(value))
  return {
    id,
    name: text(item.name),
    description: text(item.description),
    location: text(item.location),
    venue: text(item.venue),
    schedule: {
      startsAt: text(schedule.startsAt),
      startsLocal: text(schedule.startsLocal),
      endsAt: nullable(schedule.endsAt),
      endsLocal: nullable(schedule.endsLocal),
      timeZone: text(schedule.timeZone),
    },
    media: { profile: flag(media.profile), banner: flag(media.banner) },
    tickets: item.tickets.map((entry) => {
      const ticket = record(entry)
      const price = ticket.priceIdr
      if (typeof price !== "number" || !Number.isSafeInteger(price)) bad()
      return {
        name: text(ticket.name),
        priceIdr: price,
        saleStart: text(ticket.saleStart),
        saleEnd: text(ticket.saleEnd),
        onSale: flag(ticket.onSale),
      }
    }),
  }
}

export function parseList(body: unknown): Array<PublicActivity> {
  const list = record(body).activities
  if (!Array.isArray(list)) bad()
  return list.map(parseActivity)
}

export async function listActivities(
  send: typeof fetch = fetch,
  signal?: AbortSignal
) {
  const response = await send("/api/v1/activities", { signal })
  if (!response.ok) throw new PublicActivityError(response.status)
  return parseList(await response.json())
}

export async function getActivity(
  id: string,
  send: typeof fetch = fetch,
  signal?: AbortSignal
) {
  if (!uuid.test(id)) throw new PublicActivityError(404)
  const response = await send(`/api/v1/activities/${id}`, { signal })
  if (!response.ok) throw new PublicActivityError(response.status)
  return parseActivity(await response.json())
}

export function mediaUrl(id: string, kind: "profile" | "banner") {
  return `/api/v1/activities/${id}/media/${kind}`
}

/** A moment in the Activity's own zone, with the zone named so it can't be misread. */
export function formatMoment(instant: string, zone: string, locale: string) {
  return new Intl.DateTimeFormat(locale, {
    weekday: "long",
    year: "numeric",
    month: "long",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
    timeZone: zone,
    timeZoneName: "short",
  }).format(new Date(instant))
}

export function formatPrice(priceIdr: number, locale: string) {
  return new Intl.NumberFormat(locale, {
    style: "currency",
    currency: "IDR",
    maximumFractionDigits: 0,
  }).format(priceIdr)
}
