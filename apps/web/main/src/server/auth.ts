import "@tanstack/react-start/server-only"
import { betterAuth } from "better-auth"
import { APIError } from "better-auth/api"
import { getMigrations } from "better-auth/db/migration"
import { bearer } from "better-auth/plugins"
import { tanstackStartCookies } from "better-auth/tanstack-start"
import { Pool } from "pg"
import { env } from "./env"
import { readLanguage } from "./language"
import { accountMail } from "./mail-templates"
import { sendMail } from "./mail"

let pool: Pool | undefined

export function authPool() {
  return (pool ??= new Pool({
    connectionString: env().DATABASE_URL,
    options: "-c search_path=auth",
    connectionTimeoutMillis: 5000,
  }))
}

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
    database: authPool(),
    baseURL: config.PORTAL_ORIGIN,
    secret: config.BETTER_AUTH_SECRET,
    user: {
      additionalFields: {
        kind: {
          type: ["internal", "organizer", "organizerStaff", "attendee"],
          defaultValue: "organizer",
          input: false,
        },
        role: { type: ["owner", "staff"], required: false, input: false },
        disabled: { type: "boolean", defaultValue: false, input: false },
      },
    },
    session: {
      fields: { userId: "user_id", expiresAt: "expires_at" },
    },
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
      session: {
        create: {
          async before(session, context) {
            const user = await context?.context.internalAdapter.findUserById(
              session.userId
            )
            if (user && "disabled" in user && user.disabled === true) {
              throw new APIError("UNAUTHORIZED", {
                code: "INVALID_EMAIL_OR_PASSWORD",
                message: "Invalid email or password",
              })
            }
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
    plugins: [bearer(), tanstackStartCookies()],
  })
}

let instance: ReturnType<typeof createAuth> | undefined

export function auth() {
  return (instance ??= createAuth())
}

export async function migrateAuth() {
  const guard = await authPool().connect()
  try {
    await guard.query("BEGIN")
    await guard.query("SELECT pg_advisory_xact_lock(4208)")
    const { runMigrations } = await getMigrations(auth().options)
    await runMigrations()
    await guard.query(`
      GRANT USAGE ON SCHEMA auth TO kemxtri_server;
      GRANT SELECT ON auth."user", auth.session TO kemxtri_server;
    `)
    await guard.query("COMMIT")
  } finally {
    guard.release(true)
  }
}
