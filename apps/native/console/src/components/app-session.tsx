import type { ReactNode } from "react"
import { SessionProvider } from "@kemxtri/auth-client/session"

import { useT } from "@/lib/i18n"
import { clearPersistedCache } from "@/lib/query-cache"
import { serverFetch, sessionStorage } from "@/lib/server"

/** Signs the app in to the server; its copy follows the UI language. */
export function AppSession({ children }: { children: ReactNode }) {
  const t = useT()
  return (
    <SessionProvider
      app="console"
      storage={sessionStorage}
      fetch={serverFetch}
      t={t}
      clearCache={clearPersistedCache}
    >
      {children}
    </SessionProvider>
  )
}
