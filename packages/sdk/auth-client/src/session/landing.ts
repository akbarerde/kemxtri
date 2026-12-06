// Where a web sign-in returns the person, and when its failure notice applies.
// No imports: the rules run in the browser, in Node tests and mirror Core.

const AUTH = "/api/auth"

/**
 * A plain path on this site, or undefined. Core applies the same rules and
 * ignores anything else, so a forged link cannot send a person elsewhere.
 */
export function safeLanding(value: string | null | undefined) {
  if (typeof value !== "string" || value.length > 512) return undefined
  if (!value.startsWith("/") || value.startsWith("//")) return undefined
  if (value === "/api" || value.startsWith("/api/")) return undefined
  for (let index = 0; index < value.length; index += 1) {
    const code = value.charCodeAt(index)
    if (code < 0x21 || code > 0x7e || code === 0x5c) return undefined
  }
  return value
}

function withLanding(path: string, next: string | null | undefined) {
  const landing = safeLanding(next)
  return landing ? `${path}?next=${encodeURIComponent(landing)}` : path
}

export const oidcLoginUrl = (next?: string | null) =>
  withLanding(`${AUTH}/oidc/start`, next)

export const oidcActivationUrl = (next?: string | null) =>
  withLanding(`${AUTH}/oidc/activate`, next)

/**
 * The failed sign-in notice belongs to a person who is not signed in. An old
 * callback link opened after signing in carries `oidcError`, but nothing failed.
 */
export function showSignInFailure(signedIn: boolean, search: string) {
  return !signedIn && new URLSearchParams(search).has("oidcError")
}

/** The same URL without `oidcError`, or undefined when it has none. */
export function withoutSignInFailure(href: string) {
  const url = new URL(href, "http://site.invalid")
  if (!url.searchParams.has("oidcError")) return undefined
  url.searchParams.delete("oidcError")
  return `${url.pathname}${url.search}${url.hash}`
}
