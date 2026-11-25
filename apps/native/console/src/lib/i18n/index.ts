/**
 * The UI language: English by default, or Bahasa Indonesia. The choice is
 * kept per PC and sets `<html lang>`.
 */
import { useSyncExternalStore } from "react"

import { en } from "./en"
import { id } from "./id"
import { makeTranslator } from "./translator"
import type { MessageKey } from "./en"
import type { Language, Params, Translator } from "./translator"

export type { Language, MessageKey, Params }

/** The translator for the app's messages. */
export type T = Translator<MessageKey>

export const DEFAULT_LANGUAGE: Language = "en"

/** Each language's name, written in that language. */
export const LANGUAGES: ReadonlyArray<{ code: Language; name: string }> = [
  { code: "en", name: "English" },
  { code: "id", name: "Bahasa Indonesia" },
]

const TRANSLATORS: Record<Language, T> = {
  en: makeTranslator("en", en),
  id: makeTranslator("id", id),
}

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
 * The translator for the current language; the same object while the
 * language stays, so it can be a `useMemo` dependency. A component that
 * shows copy, numbers or dates calls this, so it re-renders on a change.
 */
export function useT(): T {
  return TRANSLATORS[useLanguage()]
}

/** The current translator, for code outside React (toasts in callbacks). */
export function getTranslator(): T {
  return TRANSLATORS[language]
}

/** One message in the current language, for code outside React. */
export function translate(key: MessageKey, params?: Params): string {
  return getTranslator()(key, params)
}
