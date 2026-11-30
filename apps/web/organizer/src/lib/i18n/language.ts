import { z } from "zod"
import { api } from "../organizer"
import type { Language } from "@workspace/ui/lib/translator"

export const languageSchema = z.enum(["id", "en"])
export const languages: ReadonlyArray<{ code: Language; label: string }> = [
  { code: "id", label: "Bahasa Indonesia" },
  { code: "en", label: "English" },
]

export function getLanguage() {
  return api<Language>("/api/organizer/language")
}

export function setLanguage({ data }: { data: Language }) {
  return api<void>("/api/organizer/language", data)
}
