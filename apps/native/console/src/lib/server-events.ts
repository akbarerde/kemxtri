/**
 * Live updates. After sign-in the app listens to the server's events; a
 * topic that changed refreshes the queries that show it. One table maps each
 * topic to the query-key prefixes of the screens it touches.
 */
import { useEffect } from "react"
import { useQueryClient } from "@tanstack/react-query"
import type { QueryKey } from "@tanstack/react-query"
import {
  configureQueries,
  invalidateTopic,
  subscribe,
} from "@kemxtri/api-client"
import type { Topic } from "@kemxtri/api-client"
import { useSession } from "@kemxtri/auth-client/session"

import { isOnline, setServerConnected, useCanWrite } from "@/lib/offline"

export const topicKeys: Record<Topic, QueryKey[]> = {
  partners: [["partners"], ["sales"], ["purchasing"]],
  inventory: [
    ["inventory"],
    ["inventory-categories"],
    ["erp-dashboard"],
    ["reports"],
  ],
  sales: [["sales"], ["erp-dashboard"], ["reports"]],
  purchasing: [["purchasing"], ["erp-dashboard"], ["reports"]],
  finance: [["finance"], ["erp-dashboard"], ["reports"]],
  studio: [["studio"], ["sales"], ["erp-dashboard"]],
  organizer: [["organizer"]],
  users: [["users"]],
}

configureQueries({ topicKeys, canWrite: isOnline, useCanWrite })

/** Listens to the server's events while signed in. */
export function useServerEvents() {
  const client = useQueryClient()
  const { status, verified, refresh } = useSession()
  const signedIn = status === "signedIn"

  useEffect(() => {
    if (!signedIn) return
    // Started without reaching the server: offline until the stream opens.
    setServerConnected(verified)
    const stop = subscribe({
      onTopic: (topic) => void invalidateTopic(client, topic),
      onConnect: async (reconnecting) => {
        if (reconnecting || !verified) {
          if (!(await refresh())) return false
          void client.invalidateQueries()
        }
        return true
      },
      onStatus: setServerConnected,
    })
    return () => {
      stop()
      setServerConnected(true)
    }
    // `verified` only matters when the stream starts.
  }, [signedIn, client, refresh])
}
