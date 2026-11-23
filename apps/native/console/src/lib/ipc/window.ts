/**
 * The app window. The native title bar is hidden (`decorations: false`), so
 * the header draws its own window buttons through these calls.
 */
import { getCurrentWindow } from "@tauri-apps/api/window"

export const minimizeWindow = () => getCurrentWindow().minimize()

export const toggleMaximizeWindow = () => getCurrentWindow().toggleMaximize()

export const closeWindow = () => getCurrentWindow().close()

/**
 * Shows the window (it starts hidden, see the launch screen) in front of
 * every other window, focused; it stays on top until released.
 */
export async function showWindowOnTop() {
  const window = getCurrentWindow()
  await window.show()
  await window.setAlwaysOnTop(true)
  await window.setFocus()
}

/** Lets other windows cover the window again. */
export const releaseWindowOnTop = () => getCurrentWindow().setAlwaysOnTop(false)

export const isWindowMaximized = () => getCurrentWindow().isMaximized()

/** Calls `handler` whenever the window is resized, maximized or restored. */
export function onWindowResized(handler: () => void): Promise<() => void> {
  return getCurrentWindow().onResized(() => handler())
}
