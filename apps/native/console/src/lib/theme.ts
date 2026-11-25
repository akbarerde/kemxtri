/**
 * Light or dark theme: the `dark` class on <html> (see docs/DESIGN.md §13).
 *
 * By default the theme follows the system, live. Picking the other theme
 * in Settings → General saves that choice; picking the system's theme again
 * clears it, so the app follows the system once more.
 * `public/theme-init.js` applies the same rule before the app renders.
 */
import { useSyncExternalStore } from "react"

export type Theme = "light" | "dark"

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

function currentTheme(): Theme {
  return document.documentElement.classList.contains("dark") ? "dark" : "light"
}

function apply(theme: Theme) {
  const root = document.documentElement
  root.classList.toggle("dark", theme === "dark")
  root.style.colorScheme = theme
  for (const listener of listeners) listener()
}

/** Shows `theme`; it is saved only when it differs from the system's. */
export function setTheme(theme: Theme) {
  try {
    if (theme === systemTheme()) localStorage.removeItem(STORAGE_KEY)
    else localStorage.setItem(STORAGE_KEY, theme)
  } catch {
    // Without storage the choice lasts until the app closes.
  }
  apply(theme)
}

// Follow the system while no choice is saved.
systemDark.addEventListener("change", () => {
  if (savedTheme() === null) apply(systemTheme())
})

function subscribe(listener: () => void) {
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}

export function useTheme(): Theme {
  return useSyncExternalStore(subscribe, currentTheme)
}
