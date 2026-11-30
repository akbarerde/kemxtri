import { StrictMode } from "react"
import { createRoot } from "react-dom/client"
import {
  MutationCache,
  QueryClient,
  QueryClientProvider,
} from "@tanstack/react-query"
import { RouterProvider } from "@tanstack/react-router"

import { AppSession } from "./components/app-session"
import { showConflict } from "./lib/conflict"
import { commandErrorMessage, isConflict } from "./lib/ipc/errors"
import { isOnline } from "./lib/offline"
import { CACHE_MAX_AGE, restoreQueryCache } from "./lib/query-cache"
import "./lib/server-events"
import { createAppRouter } from "./router"

import "@workspace/ui/globals.css"
import "./app.css"

// A server error is an answer, not a network blip: retrying a "not found" or
// a validation error only delays it. The cache lives as long as it is kept on
// disk (a restored query must not be collected first).
const queryClient = new QueryClient({
  defaultOptions: {
    queries: { retry: false, gcTime: CACHE_MAX_AGE },
    mutations: { retry: false },
  },
  mutationCache: new MutationCache({
    // The second guard (buttons are disabled first): no change while offline.
    onMutate: () => {
      if (!isOnline()) {
        throw Object.assign(new Error("Offline"), {
          kind: "Database",
          message: "Could not reach the KEMXTRI server.",
          text: { key: "error.offline", params: {} },
        })
      }
    },
    // Whoever shows the error, a lost race also offers Reload.
    onError: (error) => {
      if (isConflict(error)) showConflict(commandErrorMessage(error))
    },
  }),
})
await restoreQueryCache(queryClient)
const router = createAppRouter(queryClient)

const rootElement = document.getElementById("root")
if (!rootElement) {
  throw new Error("Root element #root is missing from index.html")
}

createRoot(rootElement).render(
  <StrictMode>
    <QueryClientProvider client={queryClient}>
      <AppSession>
        <RouterProvider router={router} />
      </AppSession>
    </QueryClientProvider>
  </StrictMode>
)
