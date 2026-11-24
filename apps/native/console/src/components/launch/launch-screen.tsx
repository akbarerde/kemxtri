import { useEffect, useRef, useState } from "react"
import { useRouterState } from "@tanstack/react-router"
import { KemxtriLogo, KemxtriMark } from "@workspace/ui/brand/kemxtri"
import { cn } from "@workspace/ui/lib/utils"

import { PlushPile } from "./physics"
import { createLaunchSound } from "./sound"
import type { LaunchSound } from "./sound"
import { releaseWindowOnTop, showWindowOnTop } from "@/lib/ipc/window"

/** Toys keep falling this long. */
const SPAWN_MS = 1400
/** The logo comes once every toy has landed, or after this long anyway. */
const LOGO_LATEST_MS = SPAWN_MS + 2600
/** A breath between the last toy landing and the logo. */
const LOGO_PAUSE_MS = 200
const REDUCED_MIN_VISIBLE_MS = 1200
/** Leaving: the backdrop and logo fade first, then the toys one by one. */
const BACKDROP_FADE_MS = 250
const LEAVE_MS = PlushPile.leaveMs + 60

/**
 * Geometry from the brand artwork (`packages/ui/src/brand/kemxtri.tsx`), in
 * px for a 64 px tall logo: the logo's viewBox is 3027 units wide, the
 * mark's 317, and the logo's "K" glyph spans units 0–443. Update these if
 * the artwork changes.
 */
const HEIGHT = 64
const UNIT = HEIGHT / 512
const LOGO_W = 3027.006 * UNIT
const MARK_W = 317.285 * UNIT
const K_W = 443 * UNIT
/** The mark sits over the logo's K once it has become the logo. */
const MARK_LEFT = (K_W - MARK_W) / 2
/** How far right the group starts, so the mark begins at the center. */
const START_X = LOGO_W / 2 - K_W / 2

/** The logo (ms from its start): dim, mark in, mark becomes logo, shine. */
const DIM = { at: 0, ms: 400 }
const MARK_IN = { at: 150, ms: 450 }
const MORPH = { at: 700, ms: 800 }
const SHINE = { at: 1600, ms: 800 }
/** The finished logo holds until this long after its start. */
const LOGO_HOLD_MS = 2800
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
 * The launch screen: fluffy toys (the lime X is KEMXTRI's mascot) fall from
 * above at random and pile up on a dark backdrop, with soft plops. Once
 * every toy has landed, the pile dims a little and the KEMXTRI mark turns
 * into the logo and a shine sweeps across it, with a whoosh and a chime.
 * When the app is ready the backdrop and logo fade and the toys fade away
 * one by one. With reduced motion the logo just shows, silently.
 *
 * The window starts hidden; it is shown once this has painted, in front of
 * every other window until the launch screen is gone.
 */
export function LaunchScreen() {
  const [phase, setPhase] = useState<"shown" | "leaving" | "done">(() =>
    alreadyLaunched() ? "done" : "shown"
  )
  const [landed, setLanded] = useState(false)
  const [minTimePassed, setMinTimePassed] = useState(false)
  const [still] = useState(prefersReducedMotion)
  const loading = useRouterState({ select: (s) => s.status === "pending" })

  const canvas = useRef<HTMLCanvasElement>(null)
  const pile = useRef<PlushPile | null>(null)
  const sound = useRef<LaunchSound | null>(null)
  const dim = useRef<HTMLDivElement>(null)
  const group = useRef<HTMLDivElement>(null)
  const mark = useRef<HTMLDivElement>(null)
  const word = useRef<HTMLDivElement>(null)
  const shine = useRef<HTMLDivElement>(null)

  // Runs once, on mount: get the toys ready (their wool takes a moment to
  // draw), show the window, then let them fall.
  useEffect(() => {
    const skipped = alreadyLaunched()
    let timer: ReturnType<typeof setTimeout> | undefined

    const prepare = () => {
      const element = canvas.current
      if (skipped || still || !element) return
      pile.current = new PlushPile({
        canvas: element,
        width: window.innerWidth,
        height: window.innerHeight,
        pixelRatio: window.devicePixelRatio,
        spawnMs: SPAWN_MS,
        onLand: (impact, size) => sound.current?.plop(impact, size),
        onAllLanded: () => setLanded(true),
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
      // The logo comes even if a toy never settles.
      timer = setTimeout(() => setLanded(true), LOGO_LATEST_MS)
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

  // Every toy has landed: the mark becomes the logo, and it shines.
  useEffect(() => {
    if (!landed || still) return
    const animations: Array<Animation> = []
    const animate = (
      element: HTMLElement | null,
      keyframes: Array<Keyframe>,
      { at, ms }: Step,
      easing: string
    ) => {
      const animation = element?.animate(keyframes, {
        delay: LOGO_PAUSE_MS + at,
        duration: ms,
        easing,
        fill: "both",
      })
      if (animation) animations.push(animation)
    }
    animate(dim.current, [{ opacity: 0 }, { opacity: 1 }], DIM, EASE_OUT)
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
    // The wordmark unfolds to the right of the K while the mark fades into
    // the K.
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
    sound.current?.logo(
      (LOGO_PAUSE_MS + MORPH.at) / 1000,
      (LOGO_PAUSE_MS + SHINE.at) / 1000
    )
    const timer = setTimeout(
      () => setMinTimePassed(true),
      LOGO_PAUSE_MS + LOGO_HOLD_MS
    )
    return () => {
      clearTimeout(timer)
      for (const animation of animations) animation.cancel()
    }
  }, [landed, still])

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

  const fade = { transitionDuration: `${BACKDROP_FADE_MS}ms` }
  return (
    <div
      data-slot="launch-screen"
      data-tauri-drag-region="deep"
      aria-busy={phase === "shown"}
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
        style={fade}
      />
      <canvas ref={canvas} aria-hidden className="absolute inset-0 size-full" />
      <div
        className={cn(
          "absolute inset-0 flex items-center justify-center transition-opacity ease-out",
          phase === "leaving" && "opacity-0"
        )}
        style={fade}
      >
        {/* A soft dim behind the logo, so it reads over the toys. */}
        <div
          ref={dim}
          className="absolute inset-0"
          style={{
            opacity: 0,
            background:
              "radial-gradient(ellipse 34% 26% at center, rgb(10 10 10 / 0.82), rgb(10 10 10 / 0.5) 55%, rgb(10 10 10 / 0))",
          }}
        />
        <div
          role="img"
          aria-label="KEMXTRI"
          className="relative"
          style={{ width: LOGO_W, height: HEIGHT }}
        >
          <div
            ref={group}
            className="absolute inset-0"
            style={
              still ? undefined : { transform: `translateX(${START_X}px)` }
            }
          >
            <div
              ref={mark}
              className="absolute top-0"
              style={{ left: MARK_LEFT, opacity: 0 }}
            >
              <KemxtriMark aria-hidden className="h-16 text-white/80" />
            </div>
            <div
              ref={word}
              className="absolute inset-0"
              style={still ? undefined : { opacity: 0 }}
            >
              <KemxtriLogo aria-hidden className="h-16 text-white/80" />
            </div>
            {/* The shine: the logo again, glowing white over the soft white
                logo, seen through a moving soft-edged band. */}
            <div
              ref={shine}
              className="absolute inset-0"
              style={{
                opacity: 0,
                filter:
                  "drop-shadow(0 0 6px rgb(255 255 255 / 0.9)) drop-shadow(0 0 18px rgb(255 255 255 / 0.6))",
                maskImage:
                  "linear-gradient(105deg, transparent 38%, black 50%, transparent 62%)",
                maskSize: "250% 100%",
                maskRepeat: "no-repeat",
                maskPosition: "150% 0",
              }}
            >
              <KemxtriLogo aria-hidden className="h-16 text-white" />
            </div>
          </div>
        </div>
      </div>
    </div>
  )
}
