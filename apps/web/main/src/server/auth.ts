import { betterAuth } from "better-auth"
import { db } from "./db"
import { env } from "./env"

export function createAuth() {
  return betterAuth({
    database: db(),
    baseURL: env().PORTAL_ORIGIN,
    secret: env().BETTER_AUTH_SECRET,
  })
}
