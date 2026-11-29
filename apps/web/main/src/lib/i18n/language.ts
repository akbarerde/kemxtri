import { createServerFn } from "@tanstack/react-start"
import { z } from "zod"
import type { Language } from "@workspace/ui/lib/translator"
import { readLanguage, writeLanguage } from "@/server/language"

export const languageSchema = z.enum(["id", "en"])
export const languages: ReadonlyArray<{ code: Language; label: string }> = [
  { code: "id", label: "Bahasa Indonesia" },
  { code: "en", label: "English" },
]

export const getLanguage = createServerFn().handler(() => readLanguage())

export const setLanguage = createServerFn({ method: "POST" })
  .validator(languageSchema)
  .handler(({ data }) => writeLanguage(data))
