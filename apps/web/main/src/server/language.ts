import "@tanstack/react-start/server-only"
import { getCookie, setCookie } from "@tanstack/react-start/server"
import type { Language } from "@workspace/ui/lib/translator"

export function readLanguage(): Language {
  return getCookie("lang") === "en" ? "en" : "id"
}

export function writeLanguage(language: Language) {
  setCookie("lang", language, {
    path: "/",
    maxAge: 60 * 60 * 24 * 365,
    sameSite: "lax",
  })
}
