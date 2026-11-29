import { createServerFn } from "@tanstack/react-start"
import { z } from "zod"
import type { Language } from "@workspace/ui/lib/translator"
import { readLanguage, writeLanguage } from "@/server/language"
import { readSession } from "@/server/session-state"
import { db } from "@/server/db"

export const languageSchema = z.enum(["id", "en"])
export const languages: ReadonlyArray<{ code: Language; label: string }> = [
  { code: "id", label: "Bahasa Indonesia" },
  { code: "en", label: "English" },
]

export const getLanguage = createServerFn().handler(async () => {
  const session = await readSession()
  return readLanguage(session?.user.id)
})

export const setLanguage = createServerFn({ method: "POST" })
  .validator(languageSchema)
  .handler(async ({ data }) => {
    const session = await readSession()
    if (session) {
      db()
        .prepare(
          "UPDATE profiles SET language = ?, updated_at_ms = ? WHERE user_id = ?"
        )
        .run(data, Date.now(), session.user.id)
    }
    writeLanguage(data)
  })
