import type { Language } from "@workspace/ui/lib/translator"
import { getTranslator } from "@/lib/i18n/translators"

export function accountMail(
  kind: "verify" | "reset",
  language: Language,
  to: string,
  url: string
) {
  const t = getTranslator(language)
  const subject = t(`mail.${kind}.subject`)
  const body = t(`mail.${kind}.body`)
  const action = t(`mail.${kind}.action`)
  const href = url
    .replaceAll("&", "&amp;")
    .replaceAll('"', "&quot;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
  return {
    to,
    subject,
    text: `${body}\n\n${action}: ${url}`,
    html: `<html lang="${language}"><body><p>${body}</p><p><a href="${href}">${action}</a></p></body></html>`,
  }
}
