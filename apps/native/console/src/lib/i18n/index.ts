/**
 * The UI language: English by default, or Bahasa Indonesia. The choice is
 * kept per PC and sets `<html lang>`.
 */
import { useSyncExternalStore } from "react"

import { en } from "./en"
import { id } from "./id"
import type { MessageKey } from "./en"

export type { MessageKey }

export type Language = "en" | "id"

export const DEFAULT_LANGUAGE: Language = "en"

/** Each language's name, written in that language. */
export const LANGUAGES: ReadonlyArray<{ code: Language; name: string }> = [
  { code: "en", name: "English" },
  { code: "id", name: "Bahasa Indonesia" },
]

const MESSAGES: Record<Language, Record<MessageKey, string>> = { en, id }

const STORAGE_KEY = "kemxtri.language"

const isLanguage = (value: unknown): value is Language =>
  value === "en" || value === "id"

function loadLanguage(): Language {
  try {
    const saved = localStorage.getItem(STORAGE_KEY)
    if (isLanguage(saved)) return saved
  } catch {
    // No storage: the default.
  }
  return DEFAULT_LANGUAGE
}

let language = loadLanguage()
document.documentElement.lang = language
const listeners = new Set<() => void>()

export function setLanguage(next: Language) {
  if (next === language) return
  language = next
  document.documentElement.lang = next
  try {
    localStorage.setItem(STORAGE_KEY, next)
  } catch {
    // Without storage the choice lasts until the app closes.
  }
  for (const listener of listeners) listener()
}

function subscribe(listener: () => void) {
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}

export function useLanguage(): Language {
  return useSyncExternalStore(subscribe, () => language)
}

/**
 * The copy for the current language. `{name}` placeholders are filled from
 * `params`.
 */
export function useT() {
  const messages = MESSAGES[useLanguage()]
  return (key: MessageKey, params?: Record<string, string | number>) => {
    const text = messages[key]
    return params
      ? text.replace(/\{(\w+)\}/g, (match, name: string) =>
          name in params ? String(params[name]) : match
        )
      : text
  }
}
