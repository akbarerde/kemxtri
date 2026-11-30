import { useEffect, useRef, useState } from "react"
import { useRouterState } from "@tanstack/react-router"
import { KemxtriLogo } from "@workspace/ui/brand/kemxtri"
import type { CSSProperties, ReactNode } from "react"

import { releaseWindowOnTop, showStartupWindow } from "@/lib/ipc/window"
import mascotUrl from "./mascot-base.png"
import { playLaunchSound } from "./sound"
import "./launch-screen.css"

const LAUNCHED_KEY = "kemxtri.launched"
const ENTRANCE_MS = 5000
const FLATTEN_AT_MS = 4300
const FLATTEN_MS = 1000
const SHINE_AT_MS = FLATTEN_AT_MS + FLATTEN_MS
const SHINE_MS = 520
const INTRO_MS = SHINE_AT_MS + SHINE_MS + 350
const STILL_MS = 450

type Phase = "preparing" | "playing" | "still" | "settled" | "leaving" | "done"

function alreadyLaunched() {
  try {
    return sessionStorage.getItem(LAUNCHED_KEY) === "1"
  } catch {
    return false
  }
}

/** Use the X in the official artwork as the destination, at any window size. */
function alignToWordmark(scene: HTMLDivElement, image: HTMLImageElement) {
  const logo = scene.querySelector<SVGSVGElement>(".launch-flat")
  const glyph = logo?.querySelector<SVGPolygonElement>('[data-letter="X"]')
  if (!logo || !glyph || !image.naturalWidth) return false
  const x = glyph.getBBox()
  const box = logo.viewBox.baseVal
  scene.style.setProperty(
    "--x-offset",
    String((x.x + x.width / 2 - box.width / 2) / box.height)
  )
  scene.style.setProperty("--x-aspect", String(x.width / box.height))
  scene.style.setProperty("--crop-left", `${(100 * x.x) / box.width}%`)
  scene.style.setProperty(
    "--crop-right",
    `${100 * (1 - (x.x + x.width) / box.width)}%`
  )
  // Trace the actual wool on a small alpha map once. Each outline point
  // travels to its counterpart on the glyph, including every sharp corner.
  const size = 96
  const sample = document.createElement("canvas")
  sample.width = sample.height = size
  const ctx = sample.getContext("2d")
  if (!ctx) return false
  let alpha: Uint8ClampedArray
  try {
    ctx.drawImage(image, 0, 0, size, size)
    alpha = ctx.getImageData(0, 0, size, size).data
  } catch {
    return false
  }
  const wool: string[] = []
  const ink: string[] = []
  const points = Array.from(glyph.points)
  const percentPoint = (px: number, py: number) =>
    `${(100 * px).toFixed(3)}% ${(100 * py).toFixed(3)}%`
  for (const [i, a] of points.entries()) {
    const b = points[(i + 1) % points.length]
    for (let step = 0; step < 8; step++) {
      const px = (a.x + ((b.x - a.x) * step) / 8 - x.x) / x.width
      const py = (a.y + ((b.y - a.y) * step) / 8 - x.y) / x.height
      ink.push(percentPoint(px, py))
      const extent = Math.max(Math.abs(px - 0.5), Math.abs(py - 0.5))
      const dx = (px - 0.5) / extent
      const dy = (py - 0.5) / extent
      let r = size / 2 - 0.5
      for (; r > 0; r--) {
        const col = Math.floor(size / 2 + dx * r)
        const row = Math.floor(size / 2 + dy * r)
        if (alpha[(row * size + col) * 4 + 3] >= 96) break
      }
      wool.push(
        percentPoint(
          0.5 + (dx * (r + 0.6)) / size,
          0.5 + (dy * (r + 0.6)) / size
        )
      )
    }
  }
  scene.style.setProperty("--loft-outline", `polygon(${wool.join(",")})`)
  scene.style.setProperty("--ink-outline", `polygon(${ink.join(",")})`)
  return true
}

/** Keep the app loading behind the intro, ready for the handoff. */
export function LaunchScreen({ children }: { children: ReactNode }) {
  const [skipped] = useState(alreadyLaunched)
  const [phase, setPhase] = useState<Phase>(skipped ? "done" : "preparing")
  const scene = useRef<HTMLDivElement>(null)
  const mascot = useRef<HTMLImageElement>(null)
  const loading = useRouterState({ select: (s) => s.status === "pending" })
  const showing = phase !== "done"

  useEffect(() => {
    if (!showing && !skipped) return
    let active = true
    let opening: Promise<void> | undefined
    let timer: number | undefined
    let stopSound: (() => void) | undefined
    const motion = window.matchMedia("(prefers-reduced-motion: reduce)")
    const decoded = mascot.current?.decode().catch(() => {})
    const settle = () => {
      motion.removeEventListener("change", onMotionChange)
      setPhase("settled")
    }
    const finishSoon = () => {
      setPhase("still")
      stopSound?.()
      window.clearTimeout(timer)
      timer = window.setTimeout(settle, STILL_MS)
    }
    const onMotionChange = () => {
      if (motion.matches) finishSoon()
    }

    // Paint the backdrop before revealing the hidden Tauri window. Start
    // the hop only when the window is visible and the wool is decoded.
    let frame = requestAnimationFrame(() => {
      frame = requestAnimationFrame(async () => {
        opening = showStartupWindow(showing).catch(() => {})
        await Promise.all([opening, decoded])
        if (!active || !showing) return
        if (
          motion.matches ||
          !scene.current ||
          !mascot.current ||
          !alignToWordmark(scene.current, mascot.current)
        ) {
          finishSoon()
        } else {
          setPhase("playing")
          stopSound = playLaunchSound(ENTRANCE_MS, SHINE_AT_MS)
          timer = window.setTimeout(settle, INTRO_MS)
        }
        motion.addEventListener("change", onMotionChange)
      })
    })
    return () => {
      active = false
      cancelAnimationFrame(frame)
      window.clearTimeout(timer)
      motion.removeEventListener("change", onMotionChange)
      stopSound?.()
      // A remount can happen while the native show/focus calls are in flight.
      if (showing) void opening?.then(releaseWindowOnTop).catch(() => {})
    }
  }, [showing, skipped])

  useEffect(() => {
    if (phase === "settled" && !loading) setPhase("leaving")
  }, [phase, loading])

  useEffect(() => {
    if (phase !== "leaving") return
    let active = true
    const finish = () => {
      if (!active) return
      try {
        sessionStorage.setItem(LAUNCHED_KEY, "1")
      } catch {
        // A reload can replay the intro when session storage is unavailable.
      }
      setPhase("done")
    }
    // The logo owns the last frame, including its delay for the backdrop.
    const exit = scene.current?.getAnimations().at(0)
    if (exit) void exit.finished.then(finish, finish)
    else finish()
    return () => {
      active = false
    }
  }, [phase])

  return (
    <>
      <div className="contents" inert={showing}>
        {children}
      </div>
      {showing && (
        <div
          data-slot="launch-screen"
          data-phase={phase}
          data-tauri-drag-region="deep"
          role="status"
          className="launch-screen fixed inset-0 z-100 grid place-items-center overflow-hidden text-foreground select-none"
          style={
            {
              "--entrance-clock": `${ENTRANCE_MS}ms`,
              "--flatten-at": `${FLATTEN_AT_MS}ms`,
              "--flatten-duration": `${FLATTEN_MS}ms`,
              "--shine-at": `${SHINE_AT_MS}ms`,
              "--shine-duration": `${SHINE_MS}ms`,
            } as CSSProperties
          }
        >
          <svg aria-hidden width="0" height="0" className="absolute">
            <defs>
              {/* One lit patch of wool spans the glyph height and its rounded edge. */}
              <pattern
                id="launch-wool"
                patternUnits="userSpaceOnUse"
                y="-16"
                width="320"
                height="544"
                viewBox="145 60 110 187"
              >
                <image href={mascotUrl} width="768" height="768" />
                <rect className="launch-wool-ink" width="768" height="768" />
              </pattern>
            </defs>
          </svg>
          <div ref={scene} className="launch-lockup">
            <div className="launch-wordmark" role="img" aria-label="KEMXTRI">
              <KemxtriLogo aria-hidden className="launch-flat" />
              <KemxtriLogo aria-hidden className="launch-shine" />
            </div>
            <div className="launch-dock" aria-hidden>
              <div className="launch-hop">
                <div className="launch-mascot">
                  <img
                    ref={mascot}
                    src={mascotUrl}
                    width={768}
                    height={768}
                    alt=""
                    draggable={false}
                  />
                  <span className="launch-pupil launch-eye-left" />
                  <span className="launch-pupil launch-eye-right" />
                </div>
              </div>
            </div>
          </div>
        </div>
      )}
    </>
  )
}
