import { createAuthClient } from "better-auth/react"

export const authClient = createAuthClient()

export function safeNext(value: string | undefined) {
  if (!value?.startsWith("/")) return "/account"
  const origin = "http://portal.local"
  const url = new URL(value, origin)
  return url.origin === origin && !url.pathname.startsWith("//")
    ? url.pathname + url.search + url.hash
    : "/account"
}
