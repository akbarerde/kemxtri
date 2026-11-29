import { z } from "zod"

const httpOrigin = z
  .url()
  .refine((value) => {
    const url = new URL(value)
    return (
      /^https?:$/.test(url.protocol) &&
      (value === url.origin || value === url.origin + "/")
    )
  })
  .transform((value) => new URL(value).origin)

const optional = <T extends z.ZodType>(schema: T) =>
  z.preprocess((value) => (value === "" ? undefined : value), schema.optional())

const schema = z.object({
  PORTAL_DATA_DIR: z.string().trim().min(1),
  PORTAL_ORIGIN: httpOrigin,
  BETTER_AUTH_SECRET: z.string().min(32),
  DATABASE_URL: z.url().refine((value) => /^postgres(?:ql)?:\/\//.test(value)),
  SERVER_URL: httpOrigin.default("http://server:8080"),
  GOOGLE_CLIENT_ID: optional(z.string()),
  GOOGLE_CLIENT_SECRET: optional(z.string()),
  RESEND_API_KEY: optional(z.string()),
  MAIL_FROM: optional(z.string()),
  CONTACT_EMAIL: optional(z.email()),
  CONTACT_PHONE: optional(z.string()),
  CONTACT_ADDRESS: optional(z.string()),
})

let parsed: z.infer<typeof schema> | undefined

export function env() {
  return (parsed ??= schema.parse(process.env))
}
