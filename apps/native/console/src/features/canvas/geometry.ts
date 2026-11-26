/**
 * Where elements are on the wristband (mm, y down). An element's frame has
 * its origin at the unrotated box's top-left; the box turns counter-
 * clockwise by `rotationDeg` about its centre, as the engine draws it.
 *
 * Pure module with type imports only, so scratch checks can load it.
 */
import type { CanvasElement } from "./element"

export interface Point {
  x: number
  y: number
}

export interface Rect {
  x: number
  y: number
  width: number
  height: number
}

const RAD = Math.PI / 180

/** Turns `v` by `deg` counter-clockwise as seen on screen (y down). */
export function turn(v: Point, deg: number): Point {
  const a = -deg * RAD
  const cos = Math.cos(a)
  const sin = Math.sin(a)
  return { x: v.x * cos - v.y * sin, y: v.x * sin + v.y * cos }
}

/** The screen angle of `v` in degrees, counter-clockwise (y down). */
export const angleOf = (v: Point) => (-Math.atan2(v.y, v.x) * 180) / Math.PI

export const centerOf = (el: CanvasElement): Point => ({
  x: el.xMm + el.widthMm / 2,
  y: el.yMm + el.heightMm / 2,
})

/** Moves the element so its box centre is at `c`. */
export const withCenter = (el: CanvasElement, c: Point): CanvasElement => ({
  ...el,
  xMm: c.x - el.widthMm / 2,
  yMm: c.y - el.heightMm / 2,
})

/** A point of the element's frame on the wristband. */
export function toWorld(el: CanvasElement, p: Point): Point {
  const c = centerOf(el)
  const v = turn(
    { x: p.x - el.widthMm / 2, y: p.y - el.heightMm / 2 },
    el.rotationDeg
  )
  return { x: c.x + v.x, y: c.y + v.y }
}

/** A wristband point in the element's frame. */
export function toLocal(el: CanvasElement, p: Point): Point {
  const c = centerOf(el)
  const v = turn({ x: p.x - c.x, y: p.y - c.y }, -el.rotationDeg)
  return { x: v.x + el.widthMm / 2, y: v.y + el.heightMm / 2 }
}

export const rectPoints = (r: Rect): Array<Point> => [
  { x: r.x, y: r.y },
  { x: r.x + r.width, y: r.y },
  { x: r.x + r.width, y: r.y + r.height },
  { x: r.x, y: r.y + r.height },
]

export function boundsOf(points: ReadonlyArray<Point>): Rect {
  const xs = points.map((p) => p.x)
  const ys = points.map((p) => p.y)
  const x = Math.min(...xs)
  const y = Math.min(...ys)
  return { x, y, width: Math.max(...xs) - x, height: Math.max(...ys) - y }
}

export function unionOf(rects: ReadonlyArray<Rect>): Rect | null {
  if (rects.length === 0) return null
  return boundsOf(rects.flatMap(rectPoints))
}

export const rectCenter = (r: Rect): Point => ({
  x: r.x + r.width / 2,
  y: r.y + r.height / 2,
})

export const containsRect = (outer: Rect, inner: Rect) =>
  inner.x >= outer.x &&
  inner.y >= outer.y &&
  inner.x + inner.width <= outer.x + outer.width &&
  inner.y + inner.height <= outer.y + outer.height

/** Everything the element covers on the wristband: its box and panel. */
export function elementInkBox(el: CanvasElement): Rect {
  const symbol = { x: 0, y: 0, width: el.widthMm, height: el.heightMm }
  const caption = el.kind.kind === "qr" ? el.kind.caption : null
  if (!caption) return symbol
  const size = el.widthMm
  return boundsOf([
    ...rectPoints(symbol),
    ...rectPoints({
      x: caption.x * size,
      y: caption.y * size,
      width: caption.width * size,
      height: caption.height * size,
    }),
  ])
}

export function elementBounds(el: CanvasElement): Rect {
  const local = [elementInkBox(el)]
  if (el.panel && !el.panel.hidden) {
    local.push({
      x: el.panel.offsetXMm,
      y: el.panel.offsetYMm,
      width: el.panel.widthMm,
      height: el.panel.heightMm,
    })
  }
  return boundsOf(local.flatMap(rectPoints).map((p) => toWorld(el, p)))
}

/**
 * The selection's frame: one element's turned box or panel, or the upright
 * bounds of several.
 */
export interface Frame {
  center: Point
  width: number
  height: number
  rotationDeg: number
}

export function elementFrame(el: CanvasElement, usePanel = true): Frame {
  const panel = usePanel && el.panel && !el.panel.hidden ? el.panel : null
  const ink = elementInkBox(el)
  const panelBox = panel && {
    x: panel.offsetXMm,
    y: panel.offsetYMm,
    width: panel.widthMm,
    height: panel.heightMm,
  }
  const box = panelBox
    ? el.kind.kind === "qr" && el.kind.caption
      ? boundsOf([...rectPoints(ink), ...rectPoints(panelBox)])
      : panelBox
    : ink
  return {
    center: toWorld(el, rectCenter(box)),
    width: box.width,
    height: box.height,
    rotationDeg: el.rotationDeg,
  }
}

export function frameOf(
  elements: ReadonlyArray<CanvasElement>,
  ids: ReadonlyArray<string>,
  usePanel = true
): Frame | null {
  const chosen = elements.filter((el) => ids.includes(el.id))
  if (chosen.length === 1) {
    return elementFrame(chosen[0], usePanel)
  }
  const bounds = unionOf(chosen.map(elementBounds))
  if (!bounds) return null
  return {
    center: rectCenter(bounds),
    width: bounds.width,
    height: bounds.height,
    rotationDeg: 0,
  }
}

/** The frame point at (u, v), 0 to 1 across and down the frame. */
export function framePoint(f: Frame, u: number, v: number): Point {
  const off = turn(
    { x: (u - 0.5) * f.width, y: (v - 0.5) * f.height },
    f.rotationDeg
  )
  return { x: f.center.x + off.x, y: f.center.y + off.y }
}
