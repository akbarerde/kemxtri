/**
 * Canvas elements as the editor holds them, and the pure edits on them.
 * Millimetres, origin at the wristband's top-left, y down; X/Y is the
 * unrotated box's top-left and rotation is counter-clockwise degrees about
 * the box centre (as the engine draws it).
 *
 * Pure module with type imports only, so scratch checks can load it.
 */
import type { T } from "../../lib/i18n"

export const BAND_WIDTH_MM = 225
export const BAND_HEIGHT_MM = 20
/** The security-cut zone at the closure end. */
export const SECURITY_CUT_MM = 25
/** The most elements a layout holds. */
export const MAX_ELEMENTS = 20

export type Font = "geistMonoBold" | "geistBold"
export type Align = "left" | "center" | "right"

export interface Color {
  c: number
  m: number
  y: number
  k: number
}

export interface Panel {
  offsetXMm: number
  offsetYMm: number
  widthMm: number
  heightMm: number
}

export type ElementKind =
  { kind: "text"; font: Font; sizePt: number; align: Align } | { kind: "qr" }

export interface CanvasElement {
  id: string
  column: string
  xMm: number
  yMm: number
  widthMm: number
  heightMm: number
  rotationDeg: number
  color: Color
  panel: Panel | null
  kind: ElementKind
  /** Elements sharing this id move as one (one level of groups). */
  group: string | null
}

export const K100: Color = { c: 0, m: 0, y: 0, k: 100 }
export const WHITE: Color = { c: 0, m: 0, y: 0, k: 0 }

export const LIMITS = {
  x: [-225, 450],
  y: [-20, 40],
  width: [1, 225],
  height: [1, 40],
  qr: [8, 20],
  sizePt: [3, 72],
  panelWidth: [0.1, 225],
  panelHeight: [0.1, 40],
  panelOffset: [-225, 225],
} as const

const clamp = (v: number, [min, max]: readonly [number, number]) =>
  Math.min(max, Math.max(min, v))

/** Rounds away float noise (1e-4 mm). */
const tidy = (v: number) => Math.round(v * 10000) / 10000

/** A text element in the middle of the wristband. */
export function newText(column: string, id: string): CanvasElement {
  return {
    id,
    column,
    xMm: 92.5,
    yMm: 7,
    widthMm: 40,
    heightMm: 6,
    rotationDeg: 0,
    color: K100,
    panel: null,
    kind: { kind: "text", font: "geistMonoBold", sizePt: 8, align: "center" },
    group: null,
  }
}

/** A 16 mm QR code in the middle of the wristband. */
export function newQr(column: string, id: string): CanvasElement {
  return {
    id,
    column,
    xMm: 104.5,
    yMm: 2,
    widthMm: 16,
    heightMm: 16,
    rotationDeg: 0,
    color: K100,
    panel: null,
    kind: { kind: "qr" },
    group: null,
  }
}

/** Keeps every value within the layout limits; a QR stays square. */
export function clampElement(el: CanvasElement): CanvasElement {
  const qr = el.kind.kind === "qr"
  const width = clamp(el.widthMm, qr ? LIMITS.qr : LIMITS.width)
  const color = {
    c: clamp(el.color.c, [0, 100]),
    m: clamp(el.color.m, [0, 100]),
    y: clamp(el.color.y, [0, 100]),
    k: clamp(el.color.k, [0, 100]),
  }
  return {
    ...el,
    xMm: clamp(el.xMm, LIMITS.x),
    yMm: clamp(el.yMm, LIMITS.y),
    widthMm: width,
    heightMm: qr ? width : clamp(el.heightMm, LIMITS.height),
    rotationDeg: tidy(((el.rotationDeg % 360) + 360) % 360) % 360,
    color,
    panel: el.panel && {
      offsetXMm: clamp(el.panel.offsetXMm, LIMITS.panelOffset),
      offsetYMm: clamp(el.panel.offsetYMm, LIMITS.panelOffset),
      widthMm: clamp(el.panel.widthMm, LIMITS.panelWidth),
      heightMm: clamp(el.panel.heightMm, LIMITS.panelHeight),
    },
    kind:
      el.kind.kind === "text"
        ? { ...el.kind, sizePt: clamp(el.kind.sizePt, LIMITS.sizePt) }
        : el.kind,
  }
}

/** Moves by `dx`, `dy` mm, keeping the position's precision. */
export function nudge(
  el: CanvasElement,
  dx: number,
  dy: number
): CanvasElement {
  return clampElement({
    ...el,
    xMm: tidy(el.xMm + dx),
    yMm: tidy(el.yMm + dy),
  })
}

/** Turns a quarter counter-clockwise. */
export function rotateQuarter(el: CanvasElement): CanvasElement {
  return clampElement({ ...el, rotationDeg: el.rotationDeg + 90 })
}

/** An on-screen approximation of a CMYK color (the preview is exact). */
export function cmykToCss({ c, m, y, k }: Color): string {
  const channel = (v: number) => Math.round(255 * (1 - v / 100) * (1 - k / 100))
  return `rgb(${channel(c)} ${channel(m)} ${channel(y)})`
}

export const sameColor = (a: Color, b: Color) =>
  a.c === b.c && a.m === b.m && a.y === b.y && a.k === b.k

/** The data column an element is bound to (ignoring case), if any. */
export function columnFor(
  el: CanvasElement,
  columns: ReadonlyArray<string>
): string | null {
  const name = el.column.trim().toLowerCase()
  return columns.find((c) => c.toLowerCase() === name) ?? null
}

/** An element as the commands return it (numbers may come as null). */
interface ElementLike {
  id: string
  column: string
  xMm: number | null
  yMm: number | null
  widthMm: number | null
  heightMm: number | null
  rotationDeg: number | null
  color: {
    c: number | null
    m: number | null
    y: number | null
    k: number | null
  }
  panel?: {
    offsetXMm: number | null
    offsetYMm: number | null
    widthMm: number | null
    heightMm: number | null
  } | null
  kind:
    | { kind: "text"; font: Font; sizePt: number | null; align: Align }
    | { kind: "qr" }
  group?: string | null
}

export function fromDto(dto: ElementLike): CanvasElement {
  const n = (v: number | null) => v ?? 0
  return {
    id: dto.id,
    column: dto.column,
    xMm: n(dto.xMm),
    yMm: n(dto.yMm),
    widthMm: n(dto.widthMm),
    heightMm: n(dto.heightMm),
    rotationDeg: n(dto.rotationDeg),
    color: {
      c: n(dto.color.c),
      m: n(dto.color.m),
      y: n(dto.color.y),
      k: n(dto.color.k),
    },
    panel: dto.panel
      ? {
          offsetXMm: n(dto.panel.offsetXMm),
          offsetYMm: n(dto.panel.offsetYMm),
          widthMm: n(dto.panel.widthMm),
          heightMm: n(dto.panel.heightMm),
        }
      : null,
    kind:
      dto.kind.kind === "text"
        ? { ...dto.kind, sizePt: n(dto.kind.sizePt) }
        : { kind: "qr" },
    group: dto.group ?? null,
  }
}

/** A short label: "Text · Name" or "QR Code · UID". */
export const elementLabel = (el: CanvasElement, t: T) =>
  `${t(el.kind.kind === "qr" ? "canvas.qrCode" : "canvas.text")} · ${el.column}`
