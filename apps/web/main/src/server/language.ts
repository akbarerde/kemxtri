import "@tanstack/react-start/server-only"
import { getCookie, setCookie } from "@tanstack/react-start/server"
import type { Language } from "@workspace/ui/lib/translator"
import { db } from "./db"
import { env } from "./env"

export function readLanguage(userId?: string): Language {
  if (userId) {
    const language = db()
      .prepare("SELECT language FROM profiles WHERE user_id = ?")
      .get(userId)?.language
    if (language === "en" || language === "id") return language
  }
  return getCookie("lang") === "en" ? "en" : "id"
}

export function writeLanguage(language: Language) {
  setCookie("lang", language, {
    path: "/",
    maxAge: 60 * 60 * 24 * 365,
    sameSite: "lax",
    secure: new URL(env().PORTAL_ORIGIN).protocol === "https:",
  })
}
