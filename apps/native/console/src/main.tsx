import { StrictMode } from "react"
import { createRoot } from "react-dom/client"
import { QueryClient, QueryClientProvider } from "@tanstack/react-query"
import { RouterProvider } from "@tanstack/react-router"

import { createAppRouter } from "./router"

import "@workspace/ui/globals.css"

const queryClient = new QueryClient()
const router = createAppRouter(queryClient)

const rootElement = document.getElementById("root")
if (!rootElement) {
  throw new Error("Root element #root is missing from index.html")
}

createRoot(rootElement).render(
  <StrictMode>
    <QueryClientProvider client={queryClient}>
      <RouterProvider router={router} />
    </QueryClientProvider>
  </StrictMode>
)
