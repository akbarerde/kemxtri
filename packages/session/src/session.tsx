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

import type { SessionMessageKey, SessionTranslate } from "./messages"

/** The API version these apps speak (`app_info.apiVersion`). */
export const API_VERSION = 1

/** Where a desktop app keeps what it needs to sign in (Tauri commands). */
export interface SessionStorage {
  getToken: (serverUrl: string) => Promise<string | null>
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

  const load = useCallback(async () => {
    setPhase({ status: "loading" })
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
  }, [lastUser, rememberUser, send, storage])

  useEffect(() => {
    void load()
  }, [load])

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
      let response: Response
      try {
        response = await send(`${server}/api/auth/sign-in/email`, {
          method: "POST",
          headers: {
            "content-type": "application/json",
            "x-device-id": device.current,
          },
          body: JSON.stringify({ email, password }),
          signal: AbortSignal.timeout(30_000),
        })
      } catch {
        throw new SessionError("session.unreachable")
      }
      const body: unknown = await response.json().catch(() => null)
      if (!response.ok) {
        const code =
          typeof body === "object" && body !== null && "code" in body
            ? body.code
            : undefined
        if (response.status === 429) throw new SessionError("session.tooMany")
        if (code === "INVALID_EMAIL_OR_PASSWORD") {
          throw new SessionError("session.wrongCredentials")
        }
        if (code === "EMAIL_NOT_VERIFIED") {
          throw new SessionError("session.notVerified")
        }
        throw new SessionError("session.failed")
      }
      const value =
        typeof body === "object" && body !== null && "token" in body
          ? body.token
          : undefined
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
        await send(`${server}/api/auth/sign-out`, {
          method: "POST",
          headers: {
            authorization: `Bearer ${value}`,
            "x-device-id": device.current,
          },
        }).catch(() => undefined)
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
      setPhase({ status: "signedIn", user, verified: true })
    },
    [rememberUser, send, storage]
  )

  const signOut = useCallback(async () => {
    const value = token.current
    if (value) {
      await send(`${url.current}/api/auth/sign-out`, {
        method: "POST",
        headers: {
          authorization: `Bearer ${value}`,
          "x-device-id": device.current,
        },
        signal: AbortSignal.timeout(10_000),
      }).catch(() => undefined)
    }
    await dropSession(null)
  }, [dropSession, send])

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
      t,
      signIn,
      signOut,
      refresh,
      retry: () => void load(),
      saveServerUrl,
    }),
    [
      appName,
      load,
      phase,
      refresh,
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
