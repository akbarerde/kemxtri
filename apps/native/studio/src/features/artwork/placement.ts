/**
 * Where artwork of any size lands on the 225 × 20 mm wristband, mirroring
 * the engine: Fill covers the wristband (overflow cut), Fit shows all of it
 * (white around), both centred.
 *
 * Pure module with type imports only, so scratch checks can load it.
 */
import type { MessageKey, T } from "../../lib/i18n"

export const BAND_WIDTH_MM = 225
export const BAND_HEIGHT_MM = 20

export type Fit = "exact" | "fill" | "fit"

export interface Placement {
  /** The artwork's size on the wristband, in mm. */
  widthMm: number
  heightMm: number
  /** Per side, in mm: cut off (Fill) or white paper (Fit). */
  cutX: number
  cutY: number
  whiteX: number
  whiteY: number
}

/** `width` × `height` in any unit (mm of a PDF, px of an image). */
export function place(width: number, height: number, fit: Fit): Placement {
  if (fit === "exact" || width <= 0 || height <= 0) {
    return {
      widthMm: BAND_WIDTH_MM,
      heightMm: BAND_HEIGHT_MM,
      cutX: 0,
      cutY: 0,
      whiteX: 0,
      whiteY: 0,
    }
  }
  const scale =
    fit === "fill"
      ? Math.max(BAND_WIDTH_MM / width, BAND_HEIGHT_MM / height)
      : Math.min(BAND_WIDTH_MM / width, BAND_HEIGHT_MM / height)
  const widthMm = width * scale
  const heightMm = height * scale
  const half = (n: number) => Math.max(0, n / 2)
  return {
    widthMm,
    heightMm,
    cutX: half(widthMm - BAND_WIDTH_MM),
    cutY: half(heightMm - BAND_HEIGHT_MM),
    whiteX: half(BAND_WIDTH_MM - widthMm),
    whiteY: half(BAND_HEIGHT_MM - heightMm),
  }
}

/** "Filled: 4.5 mm cut from the left and right.", or "Fits exactly." */
export function describePlacement(p: Placement, fit: Fit, t: T): string {
  const say = (key: MessageKey, n: number) => t(key, { mm: `${t.fixed(n)} mm` })
  if (fit === "fill") {
    if (p.cutX >= 0.05) return say("artwork.placement.fillX", p.cutX)
    if (p.cutY >= 0.05) return say("artwork.placement.fillY", p.cutY)
  }
  if (fit === "fit") {
    if (p.whiteX >= 0.05) return say("artwork.placement.fitX", p.whiteX)
    if (p.whiteY >= 0.05) return say("artwork.placement.fitY", p.whiteY)
  }
  return t("artwork.placement.exact")
}

/** An image's resolution on the wristband, in dots per inch. */
export function dpiOf(widthPx: number, placedWidthMm: number): number {
  return widthPx / (placedWidthMm / 25.4)
}

export const SHARP_DPI = 300
