import { createFileRoute } from "@tanstack/react-router"
import { WebAccount } from "@workspace/session/web"
import { KemxtriLogo } from "@workspace/ui/brand/kemxtri"

export const Route = createFileRoute("/")({
  component: Home,
})

function Home() {
  return (
    <main className="mx-auto flex min-h-svh w-full max-w-6xl flex-col items-start gap-5 px-5 py-10 sm:px-8 sm:py-16">
      <KemxtriLogo className="h-5 text-foreground" />
      <h1 className="font-heading text-4xl font-semibold">KEMXTRI Team</h1>
      <p className="text-muted-foreground">
        Aplikasi petugas acara sedang disiapkan.
      </p>
      <WebAccount trackActivity />
    </main>
  )
}
