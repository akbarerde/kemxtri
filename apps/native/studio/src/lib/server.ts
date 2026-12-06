/**
 * How the app reaches `kemxtri-server`: Tauri's HTTP client (the webview's
 * own `fetch` would send an `Origin`, which makes the server treat the call
 * as a browser's), and where the session token, device id and server URL
 * are kept (the OS keychain and the settings file, through Tauri commands).
 */
import { fetch as tauriFetch } from "@tauri-apps/plugin-http"
import type { SessionStorage } from "@kemxtri/auth-client/session"

import { commands } from "@/lib/ipc/bindings"

/**
 * `fetch` for the server; it never follows a redirect. Tauri's client adds
 * the webview's `Origin` unless the call passes an empty one (which it
 * strips), and the server must not see an `Origin` from a desktop app.
 */
export const serverFetch: typeof fetch = (input, init) => {
  const headers = new Headers(init?.headers)
  headers.set("origin", "")
  return tauriFetch(input, { ...init, headers, maxRedirections: 0 })
}

export const sessionStorage: SessionStorage = {
  getToken: (serverUrl) => commands.sessionGet(serverUrl),
  signInBrowser: (serverUrl) => commands.sessionBrowser(serverUrl),
  signOutBrowser: (serverUrl) => commands.sessionBrowserLogout(serverUrl),
  retryBrowserLogout: (serverUrl) =>
    commands.sessionBrowserRetryLogout(serverUrl),
  setToken: async (token, serverUrl) =>
    void (await commands.sessionSet(token, serverUrl)),
  clearToken: async () => void (await commands.sessionClear()),
  deviceId: () => commands.deviceId(),
  getServerUrl: () => commands.serverUrlGet(),
  setServerUrl: async (url) => void (await commands.serverUrlSet(url)),
}
