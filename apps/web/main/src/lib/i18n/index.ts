import { useLoaderData } from "@tanstack/react-router"
import { makeTranslator } from "@workspace/ui/lib/translator"
import type { Language } from "@workspace/ui/lib/translator"
import { en } from "./en"
import { id } from "./id"

const translators = {
  en: makeTranslator("en", en),
  id: makeTranslator("id", id),
}

export function getTranslator(language: Language = "id") {
  return translators[language]
}

export function useT() {
  return getTranslator(useLoaderData({ from: "__root__" }))
}
