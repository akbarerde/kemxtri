import { useEffect, useRef, useState } from "react"
import { useQuery } from "@tanstack/react-query"
import { useRouterState } from "@tanstack/react-router"
import { KemxtriLogo, KemxtriMark } from "@workspace/ui/brand/kemxtri"
import { cn } from "@workspace/ui/lib/utils"

import { playLaunchSound } from "./launch-sound"
import { appInfoQuery } from "@/lib/ipc/queries"
import { releaseWindowOnTop, showWindowOnTop } from "@/lib/ipc/window"

/**
 * Geometry from the brand artwork (`packages/ui/src/brand/kemxtri.tsx`), in
 * px for a 32 px tall logo: the logo's viewBox is 3027 units wide, the
 * mark's 317, and the logo's "K" glyph spans units 0–443. Update these if
 * the artwork changes.
 */
const HEIGHT = 32
const UNIT = HEIGHT / 512
const LOGO_W = 3027.006 * UNIT
const MARK_W = 317.285 * UNIT
const K_W = 443 * UNIT
/** The mark sits over the logo's K once it has become the logo. */
const MARK_LEFT = (K_W - MARK_W) / 2
/** How far right the group starts, so the mark begins at the center. */
const START_X = LOGO_W / 2 - K_W / 2

/** The animation (ms): mark in, mark becomes logo, shine. */
const MARK_IN = { at: 0, ms: 450 }
const MORPH = { at: 550, ms: 800 }
const SHINE = { at: 1450, ms: 800 }
/** The launch screen holds the finished logo a moment before fading. */
const MIN_VISIBLE_MS = 2600
const REDUCED_MIN_VISIBLE_MS = 1200
const FADE_MS = 300
const EASE_OUT = "cubic-bezier(0.2, 0.8, 0.2, 1)"
const EASE_IN_OUT = "cubic-bezier(0.65, 0, 0.35, 1)"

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

type Step = { at: number; ms: number }

/**
 * The launch screen: the KEMXTRI mark turns into the logo and a shine
 * sweeps across it, with a short sound. With reduced motion the logo just
 * shows, silently. The window starts hidden; it is shown once this has
 * painted, in front of every other window until the launch screen is gone.
 */
export function LaunchScreen() {
  const [phase, setPhase] = useState<"shown" | "fading" | "done">(() =>
    alreadyLaunched() ? "done" : "shown"
  )
  const [minTimePassed, setMinTimePassed] = useState(false)
  const [still] = useState(prefersReducedMotion)
  const loading = useRouterState({ select: (s) => s.status === "pending" })
  const { data: info } = useQuery(appInfoQuery)

  const group = useRef<HTMLDivElement>(null)
  const mark = useRef<HTMLDivElement>(null)
  const word = useRef<HTMLDivElement>(null)
  const shine = useRef<HTMLDivElement>(null)

  // Runs once, on mount: show the window, then play.
  useEffect(() => {
    const skipped = alreadyLaunched()
    const animations: Array<Animation> = []
    let timer: ReturnType<typeof setTimeout> | undefined

    const animate = (
      element: HTMLElement | null,
      keyframes: Array<Keyframe>,
      { at, ms }: Step,
      easing: string
    ) => {
      const animation = element?.animate(keyframes, {
        delay: at,
        duration: ms,
        easing,
        fill: "both",
      })
      if (animation) animations.push(animation)
    }

    const play = () => {
      if (skipped) return
      if (still) {
        timer = setTimeout(() => setMinTimePassed(true), REDUCED_MIN_VISIBLE_MS)
        return
      }
      animate(
        mark.current,
        [
          { opacity: 0, transform: "scale(0.6)" },
          { opacity: 1, transform: "scale(1)" },
        ],
        MARK_IN,
        EASE_OUT
      )
      animate(
        group.current,
        [
          { transform: `translateX(${START_X}px)` },
          { transform: "translateX(0)" },
        ],
        MORPH,
        EASE_IN_OUT
      )
      // The wordmark unfolds to the right of the K while the mark fades
      // into the K.
      animate(
        word.current,
        [
          { opacity: 0, clipPath: `inset(0 ${LOGO_W - K_W}px 0 0)` },
          { opacity: 1, offset: 0.45 },
          { opacity: 1, clipPath: "inset(0 0 0 0)" },
        ],
        MORPH,
        EASE_IN_OUT
      )
      animate(
        mark.current,
        [{ opacity: 1 }, { opacity: 0 }],
        { at: MORPH.at + 100, ms: MORPH.ms * 0.45 },
        EASE_IN_OUT
      )
      animate(
        shine.current,
        [
          { opacity: 1, maskPosition: "150% 0" },
          { opacity: 1, maskPosition: "-50% 0" },
        ],
        SHINE,
        "ease-in-out"
      )
      playLaunchSound(MORPH.at / 1000, SHINE.at / 1000)
      timer = setTimeout(() => setMinTimePassed(true), MIN_VISIBLE_MS)
    }

    // Two frames: the first paint is on screen before the window appears,
    // and the animation starts with the window.
    const frame = requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        showWindowOnTop()
          .then(() => (skipped ? releaseWindowOnTop() : undefined))
          .catch(() => {})
          .finally(play)
      })
    )
    return () => {
      cancelAnimationFrame(frame)
      clearTimeout(timer)
      for (const animation of animations) animation.cancel()
    }
  }, [still])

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

  useEffect(() => {
    if (phase === "done") releaseWindowOnTop().catch(() => {})
  }, [phase])

  if (phase === "done") return null

  return (
    <div
      data-slot="launch-screen"
      data-tauri-drag-region="deep"
      aria-busy={phase === "shown"}
      className={cn(
        "fixed inset-0 z-100 flex flex-col items-center justify-center bg-background transition-opacity ease-out",
        phase === "fading" && "pointer-events-none opacity-0"
      )}
      style={{ transitionDuration: `${FADE_MS}ms` }}
    >
      <div
        role="img"
        aria-label="KEMXTRI"
        className="relative"
        style={{ width: LOGO_W, height: HEIGHT }}
      >
        <div
          ref={group}
          className="absolute inset-0"
          style={still ? undefined : { transform: `translateX(${START_X}px)` }}
        >
          <div
            ref={mark}
            className="absolute top-0"
            style={{ left: MARK_LEFT, opacity: 0 }}
          >
            <KemxtriMark aria-hidden className="h-8 text-foreground" />
          </div>
          <div
            ref={word}
            className="absolute inset-0"
            style={still ? undefined : { opacity: 0 }}
          >
            <KemxtriLogo aria-hidden className="h-8 text-foreground" />
          </div>
          {/* The shine: the logo again in a light color, seen through a
              moving soft-edged band. */}
          <div
            ref={shine}
            className="absolute inset-0"
            style={{
              opacity: 0,
              maskImage:
                "linear-gradient(105deg, transparent 40%, black 50%, transparent 60%)",
              maskSize: "250% 100%",
              maskRepeat: "no-repeat",
              maskPosition: "150% 0",
            }}
          >
            <KemxtriLogo
              aria-hidden
              className="h-8 text-background/85 dark:text-muted-foreground"
            />
          </div>
        </div>
      </div>
      {info && (
        <p className="absolute bottom-6 text-xs text-muted-foreground tabular-nums">
          v{info.version}
        </p>
      )}
    </div>
  )
}
