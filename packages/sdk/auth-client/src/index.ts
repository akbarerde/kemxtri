import { oidcActivationUrl } from "./session/landing"

export type DesktopApp = "console" | "studio"

export type AuthOptions = {
  google: boolean
  oidc?: boolean
  oidcNative?: Partial<Record<DesktopApp, boolean>>
}

export type WebUser = { id: string; name: string; email: string }

type Activation =
  | { method: "password"; email: string; password: string }
  | { method: "recovery"; code: string }

const AUTH = "/api/auth"

export const oidcLoginPath = `${AUTH}/oidc/start`
export {
  oidcActivationUrl,
  oidcLoginUrl,
  safeLanding,
  showSignInFailure,
  withoutSignInFailure,
} from "./session/landing"
export const googleActivationPath = `${AUTH}/google?activate=true`

export async function readAuthOptions(send: typeof fetch = fetch, server = "") {
  const response = await send(`${server}${AUTH}/options`, {
    signal: AbortSignal.timeout(10_000),
  })
  if (!response.ok) return { google: false } as AuthOptions
  return (await response.json()) as AuthOptions
}

/** Whether a desktop app signs in through the browser. Throws when unknown. */
export async function readDesktopSignIn(
  send: typeof fetch,
  server: string,
  app: DesktopApp
) {
  const response = await send(`${server}${AUTH}/options`, {
    signal: AbortSignal.timeout(10_000),
  })
  if (!response.ok) throw new Error(`Sign-in options: ${response.status}`)
  const options = (await response.json()) as AuthOptions
  return options.oidcNative?.[app] === true
}

export async function readWebUser(signal?: AbortSignal) {
  const response = await fetch(`${AUTH}/get-session`, {
    credentials: "same-origin",
    signal,
  })
  if (!response.ok) return null
  const session = (await response.json()) as { user: WebUser } | null
  return session?.user ?? null
}

export async function postWebAuth(path: string, data: unknown) {
  const response = await fetch(`${AUTH}/${path}`, {
    method: "POST",
    credentials: "same-origin",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(data),
  })
  if (response.ok) return { error: undefined }
  const body = (await response.json().catch(() => null)) as {
    code?: string
  } | null
  return { error: { status: response.status, code: body?.code } }
}

function navigationUrl(value: unknown) {
  if (typeof value !== "string") return null
  try {
    const url = new URL(value)
    if (url.username || url.password) return null
    return url.protocol === "https:" ||
      (url.protocol === "http:" && url.hostname === "127.0.0.1")
      ? url.href
      : null
  } catch {
    return null
  }
}

export async function activateWebAccount(input: Activation, next?: string) {
  const response = await fetch(oidcActivationUrl(next), {
    method: "POST",
    credentials: "same-origin",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(input),
  })
  if (!response.ok) return false
  const result = (await response.json()) as { authorizationUrl?: unknown }
  const url = navigationUrl(result.authorizationUrl)
  if (!url) return false
  window.location.assign(url)
  return true
}

export async function signOutWeb() {
  const response = await fetch(`${AUTH}/sign-out`, {
    method: "POST",
    credentials: "same-origin",
  })
  if (!response.ok) return false
  const body = (await response.json().catch(() => null)) as {
    logoutUrl?: unknown
  } | null
  const url = navigationUrl(body?.logoutUrl)
  window.location.assign(url ?? "/")
  return true
}

export function signInLegacyDesktop(
  send: typeof fetch,
  server: string,
  deviceId: string,
  email: string,
  password: string
) {
  return send(`${server}${AUTH}/sign-in/email`, {
    method: "POST",
    headers: { "Content-Type": "application/json", "X-Device-ID": deviceId },
    body: JSON.stringify({ email, password }),
    signal: AbortSignal.timeout(30_000),
  })
}

export function signOutDesktop(
  send: typeof fetch,
  server: string,
  deviceId: string,
  token: string
) {
  return send(`${server}${AUTH}/sign-out`, {
    method: "POST",
    headers: { Authorization: `Bearer ${token}`, "X-Device-ID": deviceId },
    signal: AbortSignal.timeout(10_000),
  })
}

export function noteUserActivity(session?: {
  send: typeof fetch
  server: string
  token: string
  app: DesktopApp
}) {
  return (session?.send ?? fetch)(`${session?.server ?? ""}${AUTH}/activity`, {
    method: "POST",
    credentials: session ? "omit" : "same-origin",
    headers: {
      "Content-Type": "application/json",
      ...(session ? { Authorization: `Bearer ${session.token}` } : {}),
    },
    body: JSON.stringify(session ? { app: session.app } : {}),
    signal: AbortSignal.timeout(10_000),
  })
}

export function watchUserActivity(record: () => void) {
  let last = -Infinity
  let timer: number | undefined
  const report = () => {
    timer = undefined
    last = performance.now()
    record()
  }
  const observe = (event: Event) => {
    if (!event.isTrusted || timer !== undefined) return
    if (event instanceof KeyboardEvent && event.repeat) return
    const remaining = 1_000 - (performance.now() - last)
    if (remaining <= 0) report()
    else timer = window.setTimeout(report, remaining)
  }
  const events = ["pointerdown", "keydown", "wheel"] as const
  for (const event of events)
    window.addEventListener(event, observe, { passive: true })
  return () => {
    if (timer !== undefined) window.clearTimeout(timer)
    for (const event of events) window.removeEventListener(event, observe)
  }
}
