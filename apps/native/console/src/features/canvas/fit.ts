/** Fit a text box to its column at a single point size for all rows. */
import {
  LIMITS,
  PANEL_INSET_MM,
  clampElement,
  hasPaddedPanel,
  paddedPanel,
  tidy,
} from "./element"
import type { CanvasElement, Font } from "./element"
import { toWorld } from "./geometry"

/** A column's largest text measurements at 1 pt (mm). */
export interface TextMetrics {
  widthPerPtMm: number
  capHeightPerPtMm: number
  inkWidthPerPtMm: number
  inkHeightPerPtMm: number
}

export const FIT_PRECISION_MM = 1e-4
const PADDING_MM = 2 * PANEL_INSET_MM
const clamp = (v: number, [min, max]: readonly [number, number]) =>
  Math.min(max, Math.max(min, v))

/** Which metrics a text needs: its column (ignoring case) and font. */
export const metricsKey = (column: string, font: Font) =>
  `${column.trim().toLowerCase()}\u0000${font}`

/** An explicitly resized panel sets the point size. Otherwise keep it if it fits. */
export function fitText(
  el: CanvasElement,
  m: TextMetrics | undefined,
  { fillPanel = false, alignToPanel = false } = {}
): CanvasElement {
  if (el.kind.kind !== "text") return el
  if (!m) {
    return fillPanel && el.panel && !el.panel.hidden
      ? { ...el, kind: { ...el.kind, fit: "panel" } }
      : el
  }
  const { kind, panel } = el
  const visible = panel && !panel.hidden
  const fit = visible
    ? fillPanel
      ? "panel"
      : (kind.fit ?? (hasPaddedPanel(el) ? "content" : "panel"))
    : kind.fit
  const fixed = visible && fit === "panel" ? panel : null
  const widthPerPt = fit ? m.inkWidthPerPtMm : m.widthPerPtMm
  const heightPerPt = fit ? m.inkHeightPerPtMm : m.capHeightPerPtMm
  const minSize = LIMITS.sizePt[0]
  // Leave space for the minimum font size when the panel is made smaller.
  const panelWidth = fixed
    ? tidy(
        Math.max(
          fixed.widthMm,
          clamp(widthPerPt * minSize, LIMITS.width) + PADDING_MM
        )
      )
    : 0
  const panelHeight = fixed
    ? tidy(
        Math.max(
          fixed.heightMm,
          clamp(heightPerPt * minSize, LIMITS.height) + PADDING_MM
        )
      )
    : 0
  const availW = panelWidth - PADDING_MM
  const availH = panelHeight - PADDING_MM
  const sizePt = fixed
    ? clamp(
        Math.min(
          fillPanel ? LIMITS.sizePt[1] : kind.sizePt,
          availW / widthPerPt,
          availH / heightPerPt
        ),
        LIMITS.sizePt
      )
    : kind.sizePt
  const naturalW = clamp(widthPerPt * sizePt, LIMITS.width)
  const naturalH = clamp(heightPerPt * sizePt, LIMITS.height)
  const w = tidy(fixed ? Math.min(naturalW, availW) : naturalW)
  const h = tidy(fixed ? Math.min(naturalH, availH) : naturalH)

  // Keep the text's alignment anchor while respecting the inset of a fixed panel.
  const align = { left: 0, center: 0.5, right: 1 }[kind.align]
  let x = (el.widthMm - w) * align
  let y = (el.heightMm - h) / 2
  if (fixed) {
    const left = fixed.offsetXMm + PANEL_INSET_MM
    const top = fixed.offsetYMm + PANEL_INSET_MM
    const freeX = availW - w
    const freeY = availH - h
    x =
      fillPanel || alignToPanel
        ? left + freeX * align
        : clamp(x, [left, left + freeX])
    y = fillPanel ? top + freeY / 2 : clamp(y, [top, top + freeY])
  }
  const nextPanel =
    panel &&
    (fit === "content" || (!fit && hasPaddedPanel(el))
      ? paddedPanel(w, h, panel)
      : {
          ...panel,
          widthMm: fixed ? panelWidth : panel.widthMm,
          heightMm: fixed ? panelHeight : panel.heightMm,
          offsetXMm: tidy(panel.offsetXMm - x),
          offsetYMm: tidy(panel.offsetYMm - y),
        })
  if (
    fit === kind.fit &&
    sizePt === kind.sizePt &&
    Math.abs(w - el.widthMm) < FIT_PRECISION_MM &&
    Math.abs(h - el.heightMm) < FIT_PRECISION_MM &&
    (!panel ||
      (nextPanel &&
        nextPanel.widthMm === panel.widthMm &&
        nextPanel.heightMm === panel.heightMm &&
        nextPanel.offsetXMm === panel.offsetXMm &&
        nextPanel.offsetYMm === panel.offsetYMm))
  ) {
    return el
  }
  const center = toWorld(el, { x: x + w / 2, y: y + h / 2 })
  return clampElement({
    ...el,
    xMm: tidy(center.x - w / 2),
    yMm: tidy(center.y - h / 2),
    widthMm: w,
    heightMm: h,
    kind: { ...kind, sizePt, fit },
    panel: nextPanel,
  })
}

/** Every text with known metrics fitted; the same array when all fit. */
export function fitTexts(
  elements: Array<CanvasElement>,
  metrics: ReadonlyMap<string, TextMetrics>,
  sequentialColumns: ReadonlySet<string>
): Array<CanvasElement> {
  const out: Array<CanvasElement> = []
  let changed = false
  for (const el of elements) {
    const m =
      el.kind.kind === "text"
        ? metrics.get(metricsKey(el.column, el.kind.font))
        : undefined
    // Upgrade earlier automatic number strips when an editable layout opens.
    let text = el
    if (
      el.kind.kind === "text" &&
      (el.kind.fit === "fillPanel" ||
        (!el.kind.fit &&
          el.panel &&
          sequentialColumns.has(el.column.trim().toLowerCase())))
    ) {
      text = { ...el, kind: { ...el.kind, fit: "content" } }
    }
    const fitted = fitText(text, m)
    if (fitted !== el) changed = true
    out.push(fitted)
  }
  return changed ? out : elements
}
