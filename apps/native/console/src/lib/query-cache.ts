/**
 * The query cache kept on this PC (IndexedDB), so the last data seen stays
 * readable while the server can't be reached. Seven days at most, thrown
 * away when the API version changes, and cleared on sign-out and when
 * another user signs in.
 */
import { createAsyncStoragePersister } from "@tanstack/query-async-storage-persister"
import {
  persistQueryClientRestore,
  persistQueryClientSubscribe,
} from "@tanstack/query-persist-client-core"
import type { QueryClient } from "@tanstack/react-query"
import { del, get, set } from "idb-keyval"
import { API_VERSION } from "@kemxtri/auth-client/session"

export const CACHE_MAX_AGE = 7 * 24 * 60 * 60 * 1000

const persister = createAsyncStoragePersister({
  key: "kemxtri-console-cache",
  throttleTime: 1000,
  // A refetch that failed (the server went away) leaves the query in the
  // error state with the data it had: what was shown is still worth keeping.
  serialize: (client) =>
    JSON.stringify({
      ...client,
      clientState: {
        ...client.clientState,
        queries: client.clientState.queries.map((query) =>
          query.state.status === "error" && query.state.data !== undefined
            ? {
                ...query,
                state: {
                  ...query.state,
                  status: "success" as const,
                  error: null,
                  fetchFailureCount: 0,
                  fetchFailureReason: null,
                },
              }
            : query
        ),
      },
    }),
  storage: {
    getItem: async (key) => (await get<string>(key)) ?? null,
    setItem: (key, value) => set(key, value),
    removeItem: (key) => del(key),
  },
})

const buster = String(API_VERSION)

/** Fills the cache from the last run, then keeps saving it. Never throws. */
export async function restoreQueryCache(queryClient: QueryClient) {
  try {
    await persistQueryClientRestore({
      queryClient,
      persister,
      maxAge: CACHE_MAX_AGE,
      buster,
    })
  } catch {
    // No IndexedDB (or a broken copy): start with an empty cache.
  }
  persistQueryClientSubscribe({
    queryClient,
    persister,
    buster,
    // Keep queries that hold data even when their last refetch failed.
    dehydrateOptions: {
      shouldDehydrateQuery: (query) => query.state.data !== undefined,
    },
  })
}

/** Removes the saved copy (the in-memory cache is cleared by the caller). */
export async function clearPersistedCache() {
  try {
    await persister.removeClient()
  } catch {
    // Nothing saved, or no storage.
  }
}
