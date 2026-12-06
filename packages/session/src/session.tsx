import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react"
import type { ReactNode } from "react"
import { useQueryClient } from "@tanstack/react-query"
import { api, configure } from "@workspace/api-client"
import type { CommandError, Role } from "@workspace/api-client"
import {
  noteUserActivity,
  readDesktopSignIn,
  signInLegacyDesktop,
  signOutDesktop,
  watchUserActivity,
} from "@workspace/auth-client"

import type { SessionMessageKey, SessionTranslate } from "./messages"

/** The API version these apps speak (`app_info.apiVersion`). */
export const API_VERSION = 1

/** Where a desktop app keeps what it needs to sign in (Tauri commands). */
export interface SessionStorage {
  getToken: (serverUrl: string) => Promise<string | null>
  signInBrowser: (serverUrl: string) => Promise<string>
  signOutBrowser: (serverUrl: string) => Promise<boolean>
  retryBrowserLogout: (serverUrl: string) => Promise<boolean>
  setToken: (token: string, serverUrl: string) => Promise<void>
  clearToken: () => Promise<void>
  deviceId: () => Promise<string>
  getServerUrl: () => Promise<string>
  setServerUrl: (url: string) => Promise<void>
}

export interface SessionUser {
  userId: string
  name: string
  email: string
  role: Role
}

export type SessionStatus = "loading" | "outdated" | "signedOut" | "signedIn"

/** Why sign-in failed or the session ended, as a message key. */
export class SessionError extends Error {
  constructor(readonly key: SessionMessageKey) {
    super(key)
  }
}

interface SessionValue {
  status: SessionStatus
  user: SessionUser | null
  /** False while the app shows the last known user without having reached the server. */
  verified: boolean
  serverUrl: string
  /** Why the app is on the sign-in screen, if it is not just a fresh start. */
  problem: SessionMessageKey | null
  appName: string
  browserSignIn: boolean
  browserLogoutPending: boolean
  retryBrowserLogout: () => Promise<void>
  t: SessionTranslate
  signIn: (email: string, password: string) => Promise<void>
  signOut: () => Promise<void>
  /** Verifies the API version and session when the connection comes back. */
  refresh: () => Promise<boolean>
  /** Starts over: reads the settings and asks the server again. */
  retry: () => void
  saveServerUrl: (url: string) => Promise<void>
}

const SessionContext = createContext<SessionValue | null>(null)

export function useSession(): SessionValue {
  const value = useContext(SessionContext)
  if (!value) throw new Error("useSession needs a SessionProvider")
  return value
}

type Phase =
  | { status: "loading" }
  | { status: "outdated" }
  | { status: "signedOut"; problem: SessionMessageKey | null }
  | { status: "signedIn"; user: SessionUser; verified: boolean }

interface Props {
  app: "console" | "studio"
  storage: SessionStorage
  /** The HTTP client to send with; desktop apps pass Tauri's, which sends no `Origin`. */
  fetch: typeof fetch
  t: SessionTranslate
  /** Removes what the app saved of the last user's data (its query cache). */
  clearCache?: () => Promise<void> | void
  children: ReactNode
}

const APP_NAMES = { console: "Console", studio: "Studio" } as const

function isOffline(error: unknown): boolean {
  return (
    typeof error === "object" &&
    error !== null &&
    "text" in error &&
    (error as CommandError).text.key === "error.offline"
  )
}

export function SessionProvider({
  app,
  storage,
  fetch: send,
  t,
  clearCache,
  children,
}: Props) {
  const queryClient = useQueryClient()
  const appName = APP_NAMES[app]
  const [phase, setPhase] = useState<Phase>({ status: "loading" })
  const [serverUrl, setServerUrl] = useState("")
  const [browserSignIn, setBrowserSignIn] = useState(false)
  const [browserLogoutPending, setBrowserLogoutPending] = useState(false)
  const token = useRef<string | null>(null)
  const device = useRef("")
  const url = useRef("")
  const latest = useRef<Phase>(phase)
  latest.current = phase
  const userKey = `kemxtri.session.${app}.user`

  const lastUser = useCallback((): SessionUser | null => {
    try {
      const saved = localStorage.getItem(userKey)
      return saved ? (JSON.parse(saved) as SessionUser) : null
    } catch {
      return null
    }
  }, [userKey])

  const rememberUser = useCallback(
    (user: SessionUser | null) => {
      const before = lastUser()
      // Another person's data must never show to this one.
      if (before && before.userId !== user?.userId) {
        queryClient.clear()
        void clearCache?.()
      }
      try {
        if (user) localStorage.setItem(userKey, JSON.stringify(user))
        else localStorage.removeItem(userKey)
      } catch {
        // Without storage the app just starts from sign-in next time.
      }
    },
    [clearCache, lastUser, queryClient, userKey]
  )

  /** Forgets the session on this PC (the server's copy is not touched). */
  const dropSession = useCallback(
    async (problem: SessionMessageKey | null) => {
      token.current = null
      try {
        await storage.clearToken()
      } catch {
        // The in-memory token is gone; the keychain entry is retried at the next start.
      }
      rememberUser(null)
      queryClient.clear()
      await clearCache?.()
      setPhase({ status: "signedOut", problem })
    },
    [clearCache, queryClient, rememberUser, storage]
  )

  const dropRef = useRef(dropSession)
  dropRef.current = dropSession

  /** Reads how the server signs this app in; throws when it can't say. */
  const readSignInMode = useCallback(
    async (server: string) => {
      const browser = await readDesktopSignIn(send, server, app)
      if (url.current === server) setBrowserSignIn(browser)
      return browser
    },
    [app, send]
  )

  const load = useCallback(async () => {
    setPhase({ status: "loading" })
    setBrowserSignIn(false)
    const [baseUrl, deviceId] = await Promise.all([
      storage.getServerUrl(),
      storage.deviceId(),
    ])
    let savedToken: string | null = null
    try {
      savedToken = await storage.getToken(baseUrl)
    } catch {
      // A broken keychain means signing in again.
    }
    url.current = baseUrl
    device.current = deviceId
    token.current = savedToken
    setServerUrl(baseUrl)
    configure({
      baseUrl,
      deviceId,
      fetch: send,
      getToken: () => (url.current === baseUrl ? token.current : null),
      onSignedOut: () => {
        if (latest.current.status === "signedIn") {
          void dropRef.current("session.expired")
        }
      },
    })

    const offline = () => {
      const user = savedToken ? lastUser() : null
      if (user) setPhase({ status: "signedIn", user, verified: false })
      else setPhase({ status: "signedOut", problem: "session.unreachable" })
    }
    try {
      const info = await api.appInfo()
      if (info.apiVersion !== API_VERSION) {
        setPhase({ status: "outdated" })
        return
      }
    } catch (error) {
      if (isOffline(error)) return offline()
      setPhase({ status: "signedOut", problem: "session.failed" })
      return
    }
    // If this fails, signing out or signing in reads it again.
    await readSignInMode(baseUrl).catch(() => undefined)
    if (url.current !== baseUrl) return
    if (!savedToken) {
      setPhase({ status: "signedOut", problem: null })
      return
    }
    try {
      const me = await api.whoami()
      if (me.kind !== "internal" || !me.role) {
        await dropRef.current("error.auth.internalOnly")
        return
      }
      const user = {
        userId: me.userId,
        name: me.name,
        email: me.email,
        role: me.role,
      }
      rememberUser(user)
      setPhase({ status: "signedIn", user, verified: true })
    } catch (error) {
      if (isOffline(error)) return offline()
      // A 401 already dropped the session through `onSignedOut`.
      if ((error as CommandError | undefined)?.kind === "Unauthorized") {
        token.current = null
        try {
          await storage.clearToken()
        } catch {
          // See dropSession.
        }
        setPhase({ status: "signedOut", problem: null })
        return
      }
      setPhase({ status: "signedOut", problem: "session.failed" })
    }
  }, [lastUser, readSignInMode, rememberUser, send, storage])

  useEffect(() => {
    void load()
  }, [load])

  // A session can end long after a start that couldn't read the options.
  const signedOut = phase.status === "signedOut"
  useEffect(() => {
    if (signedOut) void readSignInMode(url.current).catch(() => undefined)
  }, [readSignInMode, signedOut])

  const signIn = useCallback(
    async (email: string, password: string) => {
      const server = url.current
      try {
        if ((await api.appInfo()).apiVersion !== API_VERSION) {
          setPhase({ status: "outdated" })
          return
        }
      } catch (error) {
        throw new SessionError(
          isOffline(error) ? "session.unreachable" : "session.failed"
        )
      }
      // Never send a password on a guess about how this server signs in.
      const browser = await readSignInMode(server).catch(() => {
        throw new SessionError("session.failed")
      })
      const value = browser
        ? await storage.signInBrowser(server).catch((error: unknown) => {
            throw new SessionError(
              error === "ACTIVATION_REQUIRED"
                ? "session.activateAccount"
                : "session.failed"
            )
          })
        : await legacySignIn(send, server, device.current, email, password)
      if (typeof value !== "string" || !value) {
        throw new SessionError("session.failed")
      }
      if (url.current !== server) throw new SessionError("session.failed")
      token.current = value
      let me
      try {
        me = await api.whoami()
      } catch (error) {
        token.current = null
        throw new SessionError(
          isOffline(error) ? "session.unreachable" : "session.failed"
        )
      }
      if (me.kind !== "internal" || !me.role) {
        await signOutDesktop(send, server, device.current, value).catch(
          () => undefined
        )
        token.current = null
        throw new SessionError("error.auth.internalOnly")
      }
      try {
        await storage.setToken(value, server)
      } catch {
        token.current = null
        throw new SessionError("session.failed")
      }
      const user = {
        userId: me.userId,
        name: me.name,
        email: me.email,
        role: me.role,
      }
      rememberUser(user)
      setBrowserLogoutPending(false)
      setPhase({ status: "signedIn", user, verified: true })
    },
    [readSignInMode, rememberUser, send, storage]
  )

  const signOut = useCallback(async () => {
    const value = token.current
    if (value) {
      const server = url.current
      try {
        if (browserSignIn) {
          setBrowserLogoutPending(!(await storage.signOutBrowser(server)))
        } else {
          const response = await signOutDesktop(
            send,
            server,
            device.current,
            value
          )
          if (!response.ok) throw new Error()
          const result = (await response.json().catch(() => null)) as {
            logoutUrl?: unknown
          } | null
          if (result?.logoutUrl) {
            setBrowserLogoutPending(!(await storage.signOutBrowser(server)))
          }
        }
      } catch {
        throw new SessionError("session.signOutUnconfirmed")
      }
    }
    await dropSession(null)
  }, [browserSignIn, dropSession, send, storage])

  const retryBrowserLogout = useCallback(async () => {
    const server = url.current
    const done = await storage.retryBrowserLogout(server).catch(() => false)
    if (done && url.current === server) setBrowserLogoutPending(false)
  }, [storage])

  const signedIn = phase.status === "signedIn"
  useEffect(() => {
    if (!signedIn) return
    return watchUserActivity(() => {
      const value = token.current
      if (!value) return
      void noteUserActivity({ send, server: url.current, app, token: value })
        .then((response) => {
          if (response.status === 401 && token.current === value) {
            void dropRef.current("session.expired")
          }
        })
        .catch(() => undefined)
    })
  }, [app, send, signedIn])

  const refresh = useCallback(async () => {
    if (latest.current.status !== "signedIn") return false
    try {
      // The server may have been updated while this app stayed open.
      const info = await api.appInfo()
      if (info.apiVersion !== API_VERSION) {
        setPhase({ status: "outdated" })
        return false
      }
      const me = await api.whoami()
      if (me.kind !== "internal" || !me.role) {
        await dropSession("error.auth.internalOnly")
        return false
      }
      const user = {
        userId: me.userId,
        name: me.name,
        email: me.email,
        role: me.role,
      }
      rememberUser(user)
      setPhase({ status: "signedIn", user, verified: true })
      return true
    } catch {
      // Offline or 401: `onSignedOut` handles the second, the first changes nothing.
      return false
    }
  }, [dropSession, rememberUser])

  const saveServerUrl = useCallback(
    async (next: string) => {
      const trimmed = next.trim().replace(/\/+$/, "")
      if (trimmed) {
        let valid = false
        try {
          const parsed = new URL(trimmed)
          // Plain http only reaches this PC: the apps never send a session
          // token unencrypted over a network (their HTTP scope agrees).
          valid =
            parsed.protocol === "https:" ||
            (parsed.protocol === "http:" &&
              ["localhost", "127.0.0.1"].includes(parsed.hostname))
        } catch {
          valid = false
        }
        if (!valid) throw new SessionError("session.serverUrlInvalid")
      }
      await storage.setServerUrl(trimmed)
      if ((await storage.getServerUrl()) !== url.current) {
        token.current = null
        setBrowserLogoutPending(false)
        rememberUser(null)
      }
      await load()
    },
    [load, rememberUser, storage]
  )

  const value = useMemo<SessionValue>(
    () => ({
      status: phase.status,
      user: phase.status === "signedIn" ? phase.user : null,
      verified: phase.status === "signedIn" ? phase.verified : false,
      serverUrl,
      problem: phase.status === "signedOut" ? phase.problem : null,
      appName,
      browserSignIn,
      browserLogoutPending,
      retryBrowserLogout,
      t,
      signIn,
      signOut,
      refresh,
      retry: () => void load(),
      saveServerUrl,
    }),
    [
      appName,
      browserSignIn,
      browserLogoutPending,
      load,
      phase,
      refresh,
      retryBrowserLogout,
      saveServerUrl,
      serverUrl,
      signIn,
      signOut,
      t,
    ]
  )

  return (
    <SessionContext.Provider value={value}>{children}</SessionContext.Provider>
  )
}

async function legacySignIn(
  send: typeof fetch,
  server: string,
  device: string,
  email: string,
  password: string
) {
  const response = await signInLegacyDesktop(
    send,
    server,
    device,
    email,
    password
  ).catch(() => {
    throw new SessionError("session.unreachable")
  })
  const body = (await response.json().catch(() => null)) as {
    token?: unknown
    code?: unknown
  } | null
  if (response.ok) return body?.token
  if (response.status === 429) throw new SessionError("session.tooMany")
  if (body?.code === "INVALID_EMAIL_OR_PASSWORD")
    throw new SessionError("session.wrongCredentials")
  if (body?.code === "EMAIL_NOT_VERIFIED")
    throw new SessionError("session.notVerified")
  throw new SessionError("session.failed")
}
