export type Language = "id" | "en"

export const languages: ReadonlyArray<{ code: Language; label: string }> = [
  { code: "id", label: "Bahasa Indonesia" },
  { code: "en", label: "English" },
]

const messages = {
  en: {
    "site.title": "KEMXTRI Ticket Marketplace",
    "site.home": "KEMXTRI Ticket Marketplace home",
    "site.language": "Language",
    "home.title": "Tickets for every event",
    "home.description":
      "Find an event, choose your ticket and pay online. Ticket sales open soon.",
    "home.organizers.title": "Organizing an event?",
    "home.organizers.body":
      "Use the organizer dashboard to order wristbands and manage your events.",
    "home.organizers.link": "Open the organizer dashboard",
  },
  id: {
    "site.title": "KEMXTRI Ticket Marketplace",
    "site.home": "Beranda KEMXTRI Ticket Marketplace",
    "site.language": "Bahasa",
    "home.title": "Tiket untuk setiap acara",
    "home.description":
      "Temukan acara, pilih tiket, lalu bayar online. Penjualan tiket segera dibuka.",
    "home.organizers.title": "Menyelenggarakan acara?",
    "home.organizers.body":
      "Gunakan dashboard organizer untuk memesan gelang dan mengelola acara Anda.",
    "home.organizers.link": "Buka dashboard organizer",
  },
} as const

export type MessageKey = keyof (typeof messages)["en"]

export function initialLanguage(): Language {
  try {
    const stored = document.cookie
      .split(";")
      .map((part) => part.trim().split("="))
      .find(([key]) => key === "lang")?.[1]
    if (stored === "en" || stored === "id") return stored
  } catch {
    // Cookies unavailable: fall through to the browser language.
  }
  return navigator.language.toLowerCase().startsWith("en") ? "en" : "id"
}

export function rememberLanguage(language: Language) {
  document.cookie = `lang=${language}; Path=/; Max-Age=31536000; SameSite=Lax`
}

export function translate(language: Language, key: MessageKey) {
  return messages[language][key]
}
