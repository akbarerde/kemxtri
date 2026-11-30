import { StrictMode } from "react"
import { createRoot } from "react-dom/client"
import { QueryClient, QueryClientProvider } from "@tanstack/react-query"
import { RouterProvider } from "@tanstack/react-router"

import { AppSession } from "./components/app-session"
import { createAppRouter } from "./router"

import "@workspace/ui/globals.css"
import "./app.css"

// IPC errors are answers, not network blips: retrying a "not found" or a
// validation error only delays it.
const queryClient = new QueryClient({
  defaultOptions: { queries: { retry: false }, mutations: { retry: false } },
})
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
