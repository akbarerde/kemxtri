/**
 * The app window. The native title bar is hidden (`decorations: false`), so
 * the header draws its own window buttons through these calls.
 */
import { getCurrentWindow } from "@tauri-apps/api/window"

export const minimizeWindow = () => getCurrentWindow().minimize()

export const toggleMaximizeWindow = () => getCurrentWindow().toggleMaximize()

export const closeWindow = () => getCurrentWindow().close()

/** The window starts hidden (see the launch screen). */
export const showWindow = () => getCurrentWindow().show()

export const isWindowMaximized = () => getCurrentWindow().isMaximized()

/** Calls `handler` whenever the window is resized, maximized or restored. */
export function onWindowResized(handler: () => void): Promise<() => void> {
  return getCurrentWindow().onResized(() => handler())
}
