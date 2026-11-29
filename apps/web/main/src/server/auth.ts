import "@tanstack/react-start/server-only"
import { betterAuth } from "better-auth"
import { APIError } from "better-auth/api"
import { tanstackStartCookies } from "better-auth/tanstack-start"
import { db } from "./db"
import { env } from "./env"
import { readLanguage } from "./language"
import { accountMail } from "./mail-templates"
import { sendMail } from "./mail"

function createAuth() {
  const config = env()
  const google =
    config.GOOGLE_CLIENT_ID && config.GOOGLE_CLIENT_SECRET
      ? {
          clientId: config.GOOGLE_CLIENT_ID,
          clientSecret: config.GOOGLE_CLIENT_SECRET,
        }
      : undefined

  return betterAuth({
    database: db(),
    baseURL: config.PORTAL_ORIGIN,
    secret: config.BETTER_AUTH_SECRET,
    emailAndPassword: {
      enabled: true,
      requireEmailVerification: true,
      minPasswordLength: 8,
      revokeSessionsOnPasswordReset: true,
      sendResetPassword: ({ user, url }) =>
        sendMail(accountMail("reset", readLanguage(user.id), user.email, url)),
    },
    emailVerification: {
      sendOnSignUp: true,
      autoSignInAfterVerification: true,
      sendVerificationEmail: ({ user, url }) =>
        sendMail(accountMail("verify", readLanguage(user.id), user.email, url)),
    },
    socialProviders: google
      ? {
          google: {
            ...google,
            mapProfileToUser(profile) {
              if (profile.email_verified !== true) {
                throw new APIError("FORBIDDEN", {
                  message: "Google email must be verified",
                })
              }
              return {}
            },
          },
        }
      : {},
    account: {
      accountLinking: { enabled: true, trustedProviders: ["google"] },
    },
    databaseHooks: {
      user: {
        create: {
          before(user) {
            if (user.email.length > 80) {
              throw new APIError("BAD_REQUEST", {
                code: "EMAIL_TOO_LONG",
                message: "Email is too long",
              })
            }
            return Promise.resolve()
          },
        },
      },
    },
    rateLimit: { enabled: true, storage: "database" },
    // Caddy sets this header from the connecting address, replacing any incoming value.
    advanced: {
      ipAddress: {
        ipAddressHeaders:
          process.env.NODE_ENV === "production" ? ["x-portal-client-ip"] : [],
      },
    },
    plugins: [tanstackStartCookies()],
  })
}

let instance: ReturnType<typeof createAuth> | undefined

export function auth() {
  return (instance ??= createAuth())
}
