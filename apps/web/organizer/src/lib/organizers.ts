// Organizer contexts of the signed-in account and the first draft application.
// The account comes from the session. The organizer chosen here only names which
// membership Core checks, and Core re-checks it on every request.

export const applicationStatuses = [
  "draft",
  "submitted",
  "under_review",
  "revision_required",
  "approved",
  "rejected",
  "appeal_under_review",
] as const

export type ApplicationStatus = (typeof applicationStatuses)[number]
export type OrganizerKind = "personal" | "organization"

export type OrganizerContext = {
  organizerId: string
  /** Null for a tenant that existed before applications. */
  kind: OrganizerKind | null
  role: "owner" | "staff"
  applicationId: string | null
  status: ApplicationStatus | null
  permissions: Array<string>
}

export type StartedDraft = {
  organizerId: string
  applicationId: string
  kind: OrganizerKind
  status: "draft"
}

const uuid = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/

export class OrganizerContextError extends Error {
  readonly status: number
  constructor(status: number) {
    super(`Organizer request failed (${status})`)
    this.status = status
  }
}

function record(value: unknown): Record<string, unknown> {
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    throw new OrganizerContextError(502)
  }
  return value as Record<string, unknown>
}

function kindOf(value: unknown): OrganizerKind | null {
  if (value === null) return null
  if (value === "personal" || value === "organization") return value
  throw new OrganizerContextError(502)
}

function statusOf(value: unknown): ApplicationStatus | null {
  if (value === null) return null
  const known = applicationStatuses.find((status) => status === value)
  if (!known) throw new OrganizerContextError(502)
  return known
}

function idOf(value: unknown): string {
  if (typeof value !== "string" || !uuid.test(value)) {
    throw new OrganizerContextError(502)
  }
  return value
}

/** Accepts only a well-formed Core answer. Anything else is a failed request. */
export function parseContexts(body: unknown): Array<OrganizerContext> {
  const list = record(body).organizers
  if (!Array.isArray(list)) throw new OrganizerContextError(502)
  const seen = new Set<string>()
  return list.map((entry) => {
    const item = record(entry)
    const organizerId = idOf(item.organizerId)
    if (seen.has(organizerId)) throw new OrganizerContextError(502)
    seen.add(organizerId)
    const applicationId =
      item.applicationId === null ? null : idOf(item.applicationId)
    const status = statusOf(item.status)
    if ((applicationId === null) !== (status === null)) {
      throw new OrganizerContextError(502)
    }
    if (item.role !== "owner" && item.role !== "staff") {
      throw new OrganizerContextError(502)
    }
    const permissions = item.permissions
    if (
      !Array.isArray(permissions) ||
      permissions.some((name) => typeof name !== "string")
    ) {
      throw new OrganizerContextError(502)
    }
    return {
      organizerId,
      kind: kindOf(item.kind),
      role: item.role,
      applicationId,
      status,
      permissions: permissions as Array<string>,
    }
  })
}

/**
 * The context the page works in. A requested organizer must be one of the
 * account's own, and an unknown one never falls back to another tenant. Without a
 * request the only organizer is chosen. With several, the person picks.
 */
export function selectContext(
  contexts: ReadonlyArray<OrganizerContext>,
  requested?: string
) {
  if (requested !== undefined) {
    return contexts.find((context) => context.organizerId === requested)
  }
  return contexts.length === 1 ? contexts[0] : undefined
}

/** Whether a person may fill in the application of this context. */
export function canEditApplication(context: OrganizerContext | undefined) {
  return (
    context?.applicationId != null &&
    context.permissions.includes("organizers.applications.write")
  )
}

export function parseStarted(body: unknown, kind: OrganizerKind): StartedDraft {
  const item = record(body)
  if (item.kind !== kind || item.status !== "draft") {
    throw new OrganizerContextError(502)
  }
  return {
    organizerId: idOf(item.organizerId),
    applicationId: idOf(item.applicationId),
    kind,
    status: "draft",
  }
}

const ORGANIZERS = "/api/v1/organizers"

export async function listOrganizers(send: typeof fetch = fetch) {
  const response = await send(ORGANIZERS, {
    credentials: "same-origin",
    redirect: "error",
  })
  if (!response.ok) throw new OrganizerContextError(response.status)
  return parseContexts(await response.json())
}

/**
 * Reuse one key until the request succeeds, so a retry after a lost response
 * returns the draft that was created instead of opening another organizer.
 */
export async function startOrganizer(
  kind: OrganizerKind,
  idempotencyKey: string,
  send: typeof fetch = fetch
) {
  const response = await send(ORGANIZERS, {
    method: "POST",
    credentials: "same-origin",
    redirect: "error",
    headers: {
      "Content-Type": "application/json",
      "Idempotency-Key": idempotencyKey,
    },
    body: JSON.stringify({ kind }),
  })
  if (!response.ok) throw new OrganizerContextError(response.status)
  return parseStarted(await response.json(), kind)
}

/** One pending key per kind, kept until that kind is started. */
export function operationKeys(
  create: () => string = () => crypto.randomUUID()
) {
  const pending = new Map<OrganizerKind, string>()
  return {
    keyFor(kind: OrganizerKind) {
      const existing = pending.get(kind)
      if (existing) return existing
      const key = create()
      pending.set(kind, key)
      return key
    },
    done(kind: OrganizerKind) {
      pending.delete(kind)
    },
  }
}
