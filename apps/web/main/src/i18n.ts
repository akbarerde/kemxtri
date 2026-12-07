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
    "home.browse": "Browse events",
    "activities.title": "Events",
    "activities.intro": "Events with tickets on sale now.",
    "activities.empty": "No events have tickets on sale right now.",
    "activities.loadFailed": "Couldn't load events. Try again.",
    "activities.notFound": "This event isn't available. It may not be on sale.",
    "activities.back": "All events",
    "activities.open": "View event",
    "activities.when": "When",
    "activities.where": "Where",
    "activities.tickets": "Tickets",
    "activities.free": "Free",
    "activities.onSale": "On sale",
    "activities.opensAt": "Opens {time}",
    "activities.closesAt": "Sale closes {time}",
    "activities.photo": "Photo of {name}",
    "activities.banner": "Banner of {name}",
    "activities.checkout": "Online checkout opens soon.",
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
    "home.browse": "Lihat acara",
    "activities.title": "Acara",
    "activities.intro": "Acara dengan tiket yang sedang dijual.",
    "activities.empty": "Belum ada acara dengan tiket yang sedang dijual.",
    "activities.loadFailed": "Acara tidak dapat dimuat. Coba lagi.",
    "activities.notFound":
      "Acara ini tidak tersedia. Mungkin tiketnya sedang tidak dijual.",
    "activities.back": "Semua acara",
    "activities.open": "Lihat acara",
    "activities.when": "Waktu",
    "activities.where": "Lokasi",
    "activities.tickets": "Tiket",
    "activities.free": "Gratis",
    "activities.onSale": "Sedang dijual",
    "activities.opensAt": "Dibuka {time}",
    "activities.closesAt": "Penjualan ditutup {time}",
    "activities.photo": "Foto {name}",
    "activities.banner": "Banner {name}",
    "activities.checkout": "Checkout online segera dibuka.",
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

export function translate(
  language: Language,
  key: MessageKey,
  params: Record<string, string> = {}
) {
  return messages[language][key].replace(
    /\{(\w+)\}/g,
    (slot, name: string) => params[name] ?? slot
  )
}
