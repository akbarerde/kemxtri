import { env } from "./env"

export async function sendMail(mail: {
  to: string
  subject: string
  html: string
  text: string
}) {
  const { RESEND_API_KEY, MAIL_FROM } = env()
  if (!RESEND_API_KEY) {
    if (process.env.NODE_ENV === "production")
      throw new Error("Email delivery is not configured")
    console.info(`[portal mail] To: ${mail.to}\n${mail.subject}\n${mail.text}`)
    return
  }
  if (!MAIL_FROM) throw new Error("MAIL_FROM is required for email delivery")
  const response = await fetch("https://api.resend.com/emails", {
    method: "POST",
    headers: {
      Authorization: `Bearer ${RESEND_API_KEY}`,
      "Content-Type": "application/json",
    },
    body: JSON.stringify({ ...mail, from: MAIL_FROM }),
    signal: AbortSignal.timeout(10_000),
  })
  if (!response.ok)
    throw new Error(`Email delivery failed (HTTP ${response.status})`)
}
