import "@tanstack/react-start/server-only"
import { getRequestHeaders } from "@tanstack/react-start/server"
import { redirect } from "@tanstack/react-router"
import { auth } from "./auth"

export async function readSession() {
  const current = await auth().api.getSession({ headers: getRequestHeaders() })
  if (!current || current.user.disabled) return null
  const { id, email, name } = current.user
  return {
    user: { id, email, name },
    session: { id: current.session.id, expiresAt: current.session.expiresAt },
  }
}

export async function requireUser(next = "/account") {
  const result = await readSession()
  if (!result) throw redirect({ to: "/sign-in", search: { next } })
  return result
}
