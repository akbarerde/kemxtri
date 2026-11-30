/**
 * Whether the app can reach the server: the events connection (set by
 * `useServerEvents`) and the browser's own idea. While it can't, the app
 * shows the last data it loaded and pauses every change.
 */
import { useSyncExternalStore } from "react"

let connected = true
let browserOnline = typeof navigator === "undefined" ? true : navigator.onLine
const listeners = new Set<() => void>()

function emit() {
  for (const listener of listeners) listener()
}

/** Called by the events connection (and at start, from the session). */
export function setServerConnected(value: boolean) {
  if (connected === value) return
  connected = value
  emit()
}

if (typeof window !== "undefined") {
  window.addEventListener("online", () => {
    browserOnline = true
    emit()
  })
  window.addEventListener("offline", () => {
    browserOnline = false
    emit()
  })
}

export function isOnline(): boolean {
  return connected && browserOnline
}

function subscribe(listener: () => void) {
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}

/** Whether the server can be reached right now. */
export function useOnline(): boolean {
  return useSyncExternalStore(subscribe, isOnline)
}

/** Whether a change may be sent now: false while offline. */
export function useCanWrite(): boolean {
  return useOnline()
}
