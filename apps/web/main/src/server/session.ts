import { createServerFn } from "@tanstack/react-start"
import { z } from "zod"
import { env } from "./env"
import { readSession, requireUser } from "./session-state"

export const getSession = createServerFn().handler(() => readSession())

export const requireSession = createServerFn()
  .validator(z.string().optional())
  .handler(({ data }) => requireUser(data))

export const getAuthOptions = createServerFn().handler(() => {
  const { GOOGLE_CLIENT_ID, GOOGLE_CLIENT_SECRET } = env()
  return { google: Boolean(GOOGLE_CLIENT_ID && GOOGLE_CLIENT_SECRET) }
})
