import { createFileRoute } from "@tanstack/react-router"
import { useEffect, useState } from "react"
import { KemxtriLogo } from "@workspace/ui/brand/kemxtri"
import { buttonVariants } from "@workspace/ui/components/button"

export const Route = createFileRoute("/")({
  component: AuthApps,
})

export function AuthApps() {
  const [sites, setSites] = useState<{
    marketplace: string
    organizer: string
    team?: string | null
  }>()
  const [failed, setFailed] = useState(false)
  useEffect(() => {
    const controller = new AbortController()
    void fetch("/api/sites", { signal: controller.signal })
      .then(async (response) => {
        if (!response.ok) throw new Error("Sites unavailable")
        setSites(await response.json())
      })
      .catch(() => {
        if (!controller.signal.aborted) setFailed(true)
      })
    return () => controller.abort()
  }, [])
  return (
    <main className="mx-auto flex min-h-svh w-full max-w-6xl flex-col items-start gap-5 px-5 py-10 sm:px-8 sm:py-16">
      <KemxtriLogo className="h-5 text-foreground" />
      <h1 className="font-heading text-4xl font-semibold">KEMXTRI Auth</h1>
      {sites ? (
        <nav aria-label="Aplikasi KEMXTRI" className="flex flex-wrap gap-3">
          <a
            className={buttonVariants({ variant: "outline" })}
            href={sites.marketplace}
          >
            Main
          </a>
          <a
            className={buttonVariants({ variant: "outline" })}
            href={`${sites.organizer}/sign-in`}
          >
            Organizer
          </a>
          {sites.team && (
            <a
              className={buttonVariants({ variant: "outline" })}
              href={sites.team}
            >
              Team
            </a>
          )}
        </nav>
      ) : (
        <p role="status" className="text-muted-foreground">
          {failed
            ? "Daftar aplikasi belum dapat dimuat."
            : "Memuat aplikasi KEMXTRI…"}
        </p>
      )}
    </main>
  )
}
