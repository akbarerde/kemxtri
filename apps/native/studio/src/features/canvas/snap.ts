/**
 * Snapping: what a dragged frame snaps to (the grid, other objects, the
 * wristband, guides) and the lines it snapped to.
 *
 * Pure module with type imports only, so scratch checks can load it.
 */
import type { Rect } from "./geometry"

export interface SnapSettings {
  grid: boolean
  objects: boolean
  /** The wristband's edges, centre lines and security-cut line. */
  page: boolean
  guides: boolean
  showGrid: boolean
  gridMm: number
}

export const DEFAULT_SNAP: SnapSettings = {
  grid: false,
  objects: true,
  page: true,
  guides: true,
  showGrid: false,
  gridMm: 1,
}

export const GRID_STEPS_MM = [0.5, 1, 2, 5, 10] as const

/** Guides: `x` are vertical lines, `y` horizontal ones (mm). */
export interface Guides {
  x: Array<number>
  y: Array<number>
}

export const NO_GUIDES: Guides = { x: [], y: [] }

export interface SnapTargets {
  x: Array<number>
  y: Array<number>
  gridMm: number | null
}

/** A line snapped to: vertical at x (`axis` "x") or horizontal at y. */
export interface SnapLine {
  axis: "x" | "y"
  at: number
}

export interface Page {
  width: number
  height: number
  /** The security-cut line's x. */
  cutX: number
}

export function snapTargets(
  others: ReadonlyArray<Rect>,
  settings: SnapSettings,
  guides: Guides,
  page: Page
): SnapTargets {
  const x: Array<number> = []
  const y: Array<number> = []
  if (settings.page) {
    x.push(0, page.width / 2, page.width, page.cutX)
    y.push(0, page.height / 2, page.height)
  }
  if (settings.objects) {
    for (const r of others) {
      x.push(r.x, r.x + r.width / 2, r.x + r.width)
      y.push(r.y, r.y + r.height / 2, r.y + r.height)
    }
  }
  if (settings.guides) {
    x.push(...guides.x)
    y.push(...guides.y)
  }
  return { x, y, gridMm: settings.grid ? settings.gridMm : null }
}

interface Hit {
  shift: number
  at: number
}

/** The nearest target to any of `values` within `tolerance`. */
function nearest(
  values: ReadonlyArray<number>,
  targets: ReadonlyArray<number>,
  gridMm: number | null,
  tolerance: number
): Hit | null {
  let best: Hit | null = null
  const consider = (value: number, target: number) => {
    const shift = target - value
    if (
      Math.abs(shift) <= tolerance &&
      (best === null || Math.abs(shift) < Math.abs(best.shift))
    ) {
      best = { shift, at: target }
    }
  }
  for (const value of values) {
    for (const target of targets) consider(value, target)
    if (gridMm !== null && gridMm > 0) {
      consider(value, Math.round(value / gridMm) * gridMm)
    }
  }
  return best
}

/** Shifts a moving rect's edges or centre onto the nearest targets. */
export function snapRect(
  rect: Rect,
  targets: SnapTargets,
  tolerance: number
): { dx: number; dy: number; lines: Array<SnapLine> } {
  const hx = nearest(
    [rect.x, rect.x + rect.width / 2, rect.x + rect.width],
    targets.x,
    targets.gridMm,
    tolerance
  )
  const hy = nearest(
    [rect.y, rect.y + rect.height / 2, rect.y + rect.height],
    targets.y,
    targets.gridMm,
    tolerance
  )
  const lines: Array<SnapLine> = []
  if (hx) lines.push({ axis: "x", at: hx.at })
  if (hy) lines.push({ axis: "y", at: hy.at })
  return { dx: hx?.shift ?? 0, dy: hy?.shift ?? 0, lines }
}

/** Snaps one coordinate (a scaled edge) on `axis`. */
export function snapCoord(
  value: number,
  axis: "x" | "y",
  targets: SnapTargets,
  tolerance: number
): { value: number; line: SnapLine | null } {
  const hit = nearest([value], targets[axis], targets.gridMm, tolerance)
  return hit
    ? { value: hit.at, line: { axis, at: hit.at } }
    : { value, line: null }
}
