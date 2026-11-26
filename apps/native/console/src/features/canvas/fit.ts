/**
 * Text boxes that fit their text, like CorelDRAW's artistic text: as wide
 * as the widest value of the column and as high as the capitals. The
 * engine aligns the text in its box and centres the capitals vertically,
 * so the box is placed to keep the printed text where it was: the left
 * edge, the centre or the right edge stays (by the alignment), and the
 * vertical centre stays.
 *
 * Pure module with relative imports only, so scratch checks can load it.
 */
import { LIMITS, clampElement, hasPaddedPanel, paddedPanel } from "./element"
import type { CanvasElement, Font } from "./element"
import { toWorld } from "./geometry"

/** A column's widest value and the font's cap height, at 1 pt (mm). */
export interface TextMetrics {
  widthPerPtMm: number
  capHeightPerPtMm: number
}

export const FIT_PRECISION_MM = 1e-4
const tidy = (v: number) => Math.round(v * 10000) / 10000
const clamp = (v: number, [min, max]: readonly [number, number]) =>
  Math.min(max, Math.max(min, v))

/** Which metrics a text needs: its column (ignoring case) and font. */
export const metricsKey = (column: string, font: Font) =>
  `${column.trim().toLowerCase()}\u0000${font}`

/** The text's box fitted to `m` at its size; unchanged when it fits. */
export function fitText(el: CanvasElement, m: TextMetrics): CanvasElement {
  if (el.kind.kind !== "text") return el
  const size = el.kind.sizePt
  const w = tidy(clamp(m.widthPerPtMm * size, LIMITS.width))
  const h = tidy(clamp(m.capHeightPerPtMm * size, LIMITS.height))
  if (
    Math.abs(w - el.widthMm) < FIT_PRECISION_MM &&
    Math.abs(h - el.heightMm) < FIT_PRECISION_MM
  ) {
    return el
  }
  // The new box in the old box's frame.
  const align = el.kind.align
  const x0 =
    align === "left"
      ? 0
      : align === "center"
        ? (el.widthMm - w) / 2
        : el.widthMm - w
  const y0 = (el.heightMm - h) / 2
  const center = toWorld(el, { x: x0 + w / 2, y: y0 + h / 2 })
  return clampElement({
    ...el,
    xMm: tidy(center.x - w / 2),
    yMm: tidy(center.y - h / 2),
    widthMm: w,
    heightMm: h,
    // Custom panels stay where they were on the wristband.
    panel:
      el.panel &&
      (hasPaddedPanel(el)
        ? paddedPanel(w, h, el.panel)
        : {
            ...el.panel,
            offsetXMm: tidy(el.panel.offsetXMm - x0),
            offsetYMm: tidy(el.panel.offsetYMm - y0),
          }),
  })
}

/** Fit the value within a resized panel, leaving 1 mm clear on each side. */
export function fitTextInPanel(
  el: CanvasElement,
  m: TextMetrics
): CanvasElement {
  const panel = el.panel
  if (!panel || panel.hidden || el.kind.kind !== "text") return el
  const sizePt = clamp(
    Math.min(
      (panel.widthMm - 2) / m.widthPerPtMm,
      (panel.heightMm - 2) / m.capHeightPerPtMm
    ),
    LIMITS.sizePt
  )
  const widthMm = tidy(clamp(m.widthPerPtMm * sizePt, LIMITS.width))
  const heightMm = tidy(clamp(m.capHeightPerPtMm * sizePt, LIMITS.height))
  const align = { left: 0, center: 0.5, right: 1 }[el.kind.align]
  const x = panel.offsetXMm + 1 + (panel.widthMm - 2 - widthMm) * align
  const y = panel.offsetYMm + (panel.heightMm - heightMm) / 2
  const center = toWorld(el, { x: x + widthMm / 2, y: y + heightMm / 2 })
  return clampElement({
    ...el,
    xMm: tidy(center.x - widthMm / 2),
    yMm: tidy(center.y - heightMm / 2),
    widthMm,
    heightMm,
    kind: { ...el.kind, sizePt },
    panel: {
      ...panel,
      offsetXMm: tidy(panel.offsetXMm - x),
      offsetYMm: tidy(panel.offsetYMm - y),
    },
  })
}

/** Every text with known metrics fitted; the same array when all fit. */
export function fitTexts(
  elements: Array<CanvasElement>,
  metrics: ReadonlyMap<string, TextMetrics>
): Array<CanvasElement> {
  const out: Array<CanvasElement> = []
  let changed = false
  for (const el of elements) {
    const m =
      el.kind.kind === "text"
        ? metrics.get(metricsKey(el.column, el.kind.font))
        : undefined
    const fitted = m ? fitText(el, m) : el
    if (fitted !== el) changed = true
    out.push(fitted)
  }
  return changed ? out : elements
}
