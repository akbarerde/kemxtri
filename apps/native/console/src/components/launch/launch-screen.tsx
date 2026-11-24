import { useEffect, useRef, useState } from "react"
import { useRouterState } from "@tanstack/react-router"
import { cn } from "@workspace/ui/lib/utils"

import { PlushPile, drawStillMascot } from "./physics"
import { createLaunchSound } from "./sound"
import type { LaunchSound } from "./sound"
import { releaseWindowOnTop, showWindowOnTop } from "@/lib/ipc/window"

/** Toys keep falling this long, then the pile settles. */
const SPAWN_MS = 1400
/** The launch screen stays at least this long before leaving. */
const MIN_VISIBLE_MS = 2900
const REDUCED_MIN_VISIBLE_MS = 1200
/** Leaving: the backdrop fades first, then the toys one by one. */
const BACKDROP_FADE_MS = 250
const LEAVE_MS = PlushPile.leaveMs + 60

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

const prefersReducedMotion = () =>
  window.matchMedia("(prefers-reduced-motion: reduce)").matches

/**
 * The launch screen: fluffy toys (the lime X is KEMXTRI's mascot) fall from
 * above at random and pile up on a dark backdrop, with soft plops; when the
 * app is ready the backdrop fades and the toys fade away one by one. With reduced motion the mascot
 * just sits in the middle, silently.
 *
 * The window starts hidden; it is shown once this has painted, in front of
 * every other window until the launch screen is gone.
 */
export function LaunchScreen() {
  const [phase, setPhase] = useState<"shown" | "leaving" | "done">(() =>
    alreadyLaunched() ? "done" : "shown"
  )
  const [minTimePassed, setMinTimePassed] = useState(false)
  const [still] = useState(prefersReducedMotion)
  const loading = useRouterState({ select: (s) => s.status === "pending" })

  const canvas = useRef<HTMLCanvasElement>(null)
  const pile = useRef<PlushPile | null>(null)
  const sound = useRef<LaunchSound | null>(null)

  // Runs once, on mount: get the toys ready (their fur takes a moment to
  // draw), show the window, then let them fall.
  useEffect(() => {
    const skipped = alreadyLaunched()
    let timer: ReturnType<typeof setTimeout> | undefined

    const prepare = () => {
      const element = canvas.current
      if (skipped || !element) return
      const width = window.innerWidth
      const height = window.innerHeight
      const pixelRatio = window.devicePixelRatio
      if (still) {
        drawStillMascot(element, width, height, pixelRatio)
        return
      }
      pile.current = new PlushPile({
        canvas: element,
        width,
        height,
        pixelRatio,
        spawnMs: SPAWN_MS,
        onLand: (impact, size) => sound.current?.plop(impact, size),
      })
    }

    const play = () => {
      if (skipped) return
      if (still) {
        timer = setTimeout(() => setMinTimePassed(true), REDUCED_MIN_VISIBLE_MS)
        return
      }
      sound.current = createLaunchSound()
      pile.current?.start()
      timer = setTimeout(() => setMinTimePassed(true), MIN_VISIBLE_MS)
    }

    // Two frames: the backdrop is on screen before the window appears.
    const frame = requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        prepare()
        showWindowOnTop()
          .then(() => (skipped ? releaseWindowOnTop() : undefined))
          .catch(() => {})
          .finally(play)
      })
    )
    return () => {
      cancelAnimationFrame(frame)
      clearTimeout(timer)
      pile.current?.stop()
      sound.current?.close()
    }
  }, [still])

  useEffect(() => {
    if (phase !== "shown" || !minTimePassed || loading) return
    markLaunched()
    pile.current?.leave()
    sound.current?.whoosh()
    setPhase("leaving")
  }, [phase, minTimePassed, loading])

  useEffect(() => {
    if (phase !== "leaving") return
    const timer = setTimeout(() => setPhase("done"), LEAVE_MS)
    return () => clearTimeout(timer)
  }, [phase])

  useEffect(() => {
    if (phase !== "done") return
    pile.current?.stop()
    pile.current = null
    sound.current?.close()
    sound.current = null
    releaseWindowOnTop().catch(() => {})
  }, [phase])

  if (phase === "done") return null

  return (
    <div
      data-slot="launch-screen"
      data-tauri-drag-region="deep"
      aria-busy={phase === "shown"}
      aria-label="KEMXTRI"
      className={cn(
        // Always on the dark backdrop, whatever the app's theme.
        "dark fixed inset-0 z-100",
        phase === "leaving" && "pointer-events-none"
      )}
    >
      <div
        className={cn(
          "absolute inset-0 bg-background transition-opacity ease-out",
          phase === "leaving" && "opacity-0"
        )}
        style={{ transitionDuration: `${BACKDROP_FADE_MS}ms` }}
      />
      <canvas
        ref={canvas}
        aria-hidden
        className={cn(
          "absolute inset-0 size-full transition-opacity ease-in",
          phase === "leaving" && still && "opacity-0"
        )}
        style={{ transitionDuration: `${BACKDROP_FADE_MS}ms` }}
      />
    </div>
  )
}
