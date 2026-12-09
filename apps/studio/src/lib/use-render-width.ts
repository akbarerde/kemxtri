import { useEffect, useState } from "react"
import type { RefObject } from "react"

const STEP_PX = 200
const MIN_PX = 400
const MAX_PX = 4000

/**
 * `window.devicePixelRatio`, updated when the window moves to a screen with
 * another scale (or the scale changes).
 */
function useDevicePixelRatio(): number {
  const [ratio, setRatio] = useState(() => window.devicePixelRatio)

  useEffect(() => {
    // Matches only the current ratio, so it fires once on any change.
    const query = window.matchMedia(`(resolution: ${ratio}dppx)`)
    const changed = () => setRatio(window.devicePixelRatio)
    query.addEventListener("change", changed)
    return () => query.removeEventListener("change", changed)
  }, [ratio])

  return ratio
}

/**
 * Device pixels to render an image across `ref`'s element: its width times
 * the screen scale, in steps of 200 (400 to 4000) to limit re-renders.
 * Follows resizes and scale changes; 0 until the element is measured.
 */
export function useRenderWidth(ref: RefObject<HTMLElement | null>): number {
  const [cssWidth, setCssWidth] = useState(0)
  const ratio = useDevicePixelRatio()

  useEffect(() => {
    const element = ref.current
    if (!element) return
    const observer = new ResizeObserver(([entry]) =>
      setCssWidth(entry.contentRect.width)
    )
    observer.observe(element)
    return () => observer.disconnect()
  }, [ref])

  if (cssWidth <= 0) return 0
  const steps = Math.ceil((cssWidth * ratio) / STEP_PX)
  return Math.min(MAX_PX, Math.max(MIN_PX, steps * STEP_PX))
}
