import { createRoot } from "react-dom/client"
import { QueryClient, QueryClientProvider } from "@tanstack/react-query"
import { configure } from "@kemxtri/api-client"
import { Toaster } from "@kemxtri/ui/components/sonner"
import VerificationPage from "@/features/verification/page"
import "@kemxtri/ui/globals.css"
import "@/app.css"

// A synthetic session. The Edge script answers the requests; nothing leaves the page.
configure({
  baseUrl: location.origin,
  getToken: () => "synthetic-session",
  deviceId: "synthetic-device",
  onSignedOut: () => {},
})

const root = document.getElementById("root")
if (!root) throw new Error("Missing verification page root")

createRoot(root).render(
  <QueryClientProvider client={new QueryClient()}>
    <VerificationPage />
    <Toaster />
  </QueryClientProvider>
)
