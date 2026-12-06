/**
 * Light or dark theme: the `dark` class on <html> (see docs/architecture/DESIGN.md §13).
 *
 * Settings → General offers Light, Dark and System. Light and Dark are
 * saved and stay put; System (the default) clears the choice, so the app
 * follows the Windows theme, live.
 * `public/theme-init.js` applies the same rule before the app renders.
 */
import { useSyncExternalStore } from "react"

/** The theme on screen. */
export type Theme = "light" | "dark"

/** The choice in Settings: a theme, or the system's. */
export type ThemePreference = Theme | "system"

/** Keep in sync with public/theme-init.js. */
const STORAGE_KEY = "kemxtri.theme"

const systemDark = window.matchMedia("(prefers-color-scheme: dark)")
const listeners = new Set<() => void>()

const systemTheme = (): Theme => (systemDark.matches ? "dark" : "light")

function savedTheme(): Theme | null {
  try {
    const saved = localStorage.getItem(STORAGE_KEY)
    return saved === "light" || saved === "dark" ? saved : null
  } catch {
    return null
  }
}

// Without storage the choice lasts until the app closes.
let unsavedPreference: ThemePreference | null = null

function currentPreference(): ThemePreference {
  return unsavedPreference ?? savedTheme() ?? "system"
}

function currentTheme(): Theme {
  return document.documentElement.classList.contains("dark") ? "dark" : "light"
}

function apply(theme: Theme) {
  const root = document.documentElement
  root.classList.toggle("dark", theme === "dark")
  root.style.colorScheme = theme
  for (const listener of listeners) listener()
}

/** Saves `preference` and shows its theme. */
export function setThemePreference(preference: ThemePreference) {
  try {
    if (preference === "system") localStorage.removeItem(STORAGE_KEY)
    else localStorage.setItem(STORAGE_KEY, preference)
    unsavedPreference = null
  } catch {
    unsavedPreference = preference
  }
  apply(preference === "system" ? systemTheme() : preference)
}

// Follow the system while System is the choice.
systemDark.addEventListener("change", () => {
  if (currentPreference() === "system") apply(systemTheme())
})

function subscribe(listener: () => void) {
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}

/** The theme on screen. */
export function useTheme(): Theme {
  return useSyncExternalStore(subscribe, currentTheme)
}

/** The choice in Settings. */
export function useThemePreference(): ThemePreference {
  return useSyncExternalStore(subscribe, currentPreference)
}
