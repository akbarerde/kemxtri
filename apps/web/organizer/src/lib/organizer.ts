import { redirect } from "@tanstack/react-router"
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
  return api<{ google: boolean }>("/api/auth/options")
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

type QuoteResult =
  | { ok: true; quote: Quote }
  | {
      ok: false
      key: string
      params: Record<string, number | string>
    }

export async function quote({
  data,
}: {
  data: Array<PriceItem>
}): Promise<QuoteResult> {
  const response = await fetch("/api/organizer/quote", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(data),
  })
  if (response.status === 422) {
    const body = (await response.json()) as {
      key: string
      params: Record<string, number | string>
    }
    return { ...body, ok: false }
  }
  if (!response.ok) throw new Error("Pricing request failed")
  return (await response.json()) as QuoteResult
}
