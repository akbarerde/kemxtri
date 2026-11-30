import { z } from "zod"
import { api } from "../portal"
import type { Language } from "@workspace/ui/lib/translator"

export const languageSchema = z.enum(["id", "en"])
export const languages: ReadonlyArray<{ code: Language; label: string }> = [
  { code: "id", label: "Bahasa Indonesia" },
  { code: "en", label: "English" },
]

export function getLanguage() {
  return api<Language>("/api/portal/language")
}

export function setLanguage({ data }: { data: Language }) {
  return api<void>("/api/portal/language", data)
}
