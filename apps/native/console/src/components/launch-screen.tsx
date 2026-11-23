import { useEffect, useState } from "react"
import { useQuery } from "@tanstack/react-query"
import { useRouterState } from "@tanstack/react-router"
import { KemxtriLogo } from "@workspace/ui/brand/kemxtri"
import { Spinner } from "@workspace/ui/components/spinner"
import { cn } from "@workspace/ui/lib/utils"

import { appInfoQuery } from "@/lib/ipc/queries"
import { showWindow } from "@/lib/ipc/window"

/** How long the launch screen stays at least, and its fade-out. */
const MIN_VISIBLE_MS = 1000
const FADE_MS = 300

/** Shown once per app start; a page reload during development skips it. */
const LAUNCHED_KEY = "kemxtri.launched"

function alreadyLaunched(): boolean {
  try {
    return sessionStorage.getItem(LAUNCHED_KEY) === "1"
  } catch {
    return false
  }
}

function markLaunched() {
  try {
    sessionStorage.setItem(LAUNCHED_KEY, "1")
  } catch {
    // Without storage a reload shows it again.
  }
}

/**
 * The launch screen: the KEMXTRI logo over the app while the first page
 * loads. The window starts hidden and is shown once this has painted.
 */
export function LaunchScreen() {
  const [phase, setPhase] = useState<"shown" | "fading" | "done">(() =>
    alreadyLaunched() ? "done" : "shown"
  )
  const [minTimePassed, setMinTimePassed] = useState(false)
  const loading = useRouterState({ select: (s) => s.status === "pending" })
  const { data: info } = useQuery(appInfoQuery)

  useEffect(() => {
    // Two frames: the first paint is on screen before the window appears.
    const frame = requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        void showWindow()
      })
    )
    const timer = setTimeout(() => setMinTimePassed(true), MIN_VISIBLE_MS)
    return () => {
      cancelAnimationFrame(frame)
      clearTimeout(timer)
    }
  }, [])

  useEffect(() => {
    if (phase !== "shown" || !minTimePassed || loading) return
    markLaunched()
    setPhase("fading")
  }, [phase, minTimePassed, loading])

  useEffect(() => {
    if (phase !== "fading") return
    const timer = setTimeout(() => setPhase("done"), FADE_MS)
    return () => clearTimeout(timer)
  }, [phase])

  if (phase === "done") return null

  return (
    <div
      data-slot="launch-screen"
      data-tauri-drag-region="deep"
      aria-busy={phase === "shown"}
      className={cn(
        "fixed inset-0 z-100 flex flex-col items-center justify-center gap-6 bg-background transition-opacity ease-out",
        phase === "fading" && "pointer-events-none opacity-0"
      )}
      style={{ transitionDuration: `${FADE_MS}ms` }}
    >
      <KemxtriLogo className="h-8 text-foreground" />
      <Spinner className="text-muted-foreground" />
      {info && (
        <p className="absolute bottom-6 text-xs text-muted-foreground tabular-nums">
          v{info.version}
        </p>
      )}
    </div>
  )
}
