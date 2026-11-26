/**
 * The workspace view: screen = world (mm) × zoom + pan. Zoom is in screen
 * pixels per millimetre; 100% is real size at 96 dpi.
 *
 * Pure module with type imports only, so scratch checks can load it.
 */
import type { Point, Rect } from "./geometry"

export interface View {
  /** Screen pixels per millimetre. */
  zoom: number
  x: number
  y: number
}

export interface Size {
  width: number
  height: number
}

export const PX_PER_MM = 96 / 25.4
export const ZOOM_MIN = 0.1 * PX_PER_MM
export const ZOOM_MAX = 32 * PX_PER_MM
/** Zoom steps of the menu, in percent. */
export const ZOOM_PRESETS = [50, 100, 200, 400, 800, 1600] as const

export const clampZoom = (zoom: number) =>
  Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, zoom))

export const zoomPercent = (view: View) => (view.zoom / PX_PER_MM) * 100

export const toScreen = (view: View, p: Point): Point => ({
  x: p.x * view.zoom + view.x,
  y: p.y * view.zoom + view.y,
})

export const toWorldPoint = (view: View, p: Point): Point => ({
  x: (p.x - view.x) / view.zoom,
  y: (p.y - view.y) / view.zoom,
})

/** Zooms by `factor`, keeping the screen point `at` still. */
export function zoomAround(view: View, factor: number, at: Point): View {
  const zoom = clampZoom(view.zoom * factor)
  const k = zoom / view.zoom
  return { zoom, x: at.x - (at.x - view.x) * k, y: at.y - (at.y - view.y) * k }
}

/** Shows `rect` whole and centred, `margin` pixels from the edges. */
export function fitView(rect: Rect, area: Size, margin = 40): View {
  const width = Math.max(rect.width, 1)
  const height = Math.max(rect.height, 1)
  const zoom = clampZoom(
    Math.min(
      (area.width - 2 * margin) / width,
      (area.height - 2 * margin) / height
    )
  )
  return {
    zoom,
    x: (area.width - width * zoom) / 2 - rect.x * zoom,
    y: (area.height - height * zoom) / 2 - rect.y * zoom,
  }
}
