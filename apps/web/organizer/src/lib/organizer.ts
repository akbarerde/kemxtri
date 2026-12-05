import { redirect } from "@tanstack/react-router"
import { quoteWristbands } from "@workspace/core-api-client"
import { readAuthOptions } from "@workspace/auth-client"
import { safeNext } from "./auth-client"
import type { StoredProfile } from "./profile"
import type { PriceItem, PriceTable, Quote } from "./protocol.gen"

/** A failed organizer request, with its HTTP status. */
export class OrganizerRequestError extends Error {
  constructor(readonly status: number) {
    super(`Organizer request failed (${status})`)
  }
}

export async function api<T>(path: string, data?: unknown): Promise<T> {
  const response = await fetch(
    path,
    data === undefined
      ? undefined
      : {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify(data),
        }
  )
  if (!response.ok) throw new OrganizerRequestError(response.status)
  return (response.status === 204 ? undefined : await response.json()) as T
}

export function getSession() {
  return api<{ user: { id: string; name: string; email: string } } | null>(
    "/api/auth/get-session"
  )
}

export async function requireSession({ data }: { data: string }) {
  const session = await getSession()
  if (!session)
    throw redirect({ to: "/sign-in", search: { next: safeNext(data) } })
  return session
}

export function getAuthOptions() {
  return readAuthOptions()
}

export function getProfile() {
  return api<StoredProfile>("/api/organizer/profile")
}

export function saveProfile({ data }: { data: StoredProfile }) {
  return api<void>("/api/organizer/profile", data)
}

export function getPriceTable() {
  return api<PriceTable | null>("/api/organizer/prices")
}

type QuoteResult = (
  | { ok: true; quote: Quote }
  | {
      ok: false
      key: string
      params: Record<string, number | string>
    }
) & { requestId?: string }

export async function quote({
  data,
}: {
  data: Array<PriceItem>
}): Promise<QuoteResult> {
  const {
    data: estimate,
    error: problem,
    response,
  } = await quoteWristbands({
    baseUrl: "/api/v1",
    body: data,
    signal: AbortSignal.timeout(30_000),
    redirect: "error",
  })
  if (!response) throw new Error("Pricing request failed")
  const requestId = response.headers.get("x-request-id") ?? undefined
  if (
    response.ok &&
    estimate &&
    typeof estimate.needsQuote === "boolean" &&
    Array.isArray(estimate.lines) &&
    [
      estimate.shippingRp,
      estimate.subtotalRp,
      estimate.taxRp,
      estimate.totalRp,
    ].every(Number.isFinite)
  ) {
    return { ok: true, quote: estimate, requestId }
  }
  return {
    ok: false,
    key:
      typeof problem?.code === "string"
        ? problem.code
        : "error.organizer.engineUnavailable",
    requestId: problem?.request_id ?? requestId,
    params: Object.fromEntries(
      Object.entries(problem?.params ?? {}).filter(
        (entry): entry is [string, number | string] =>
          typeof entry[1] === "number" || typeof entry[1] === "string"
      )
    ),
  }
}
