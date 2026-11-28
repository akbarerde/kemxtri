/**
 * Canvas elements as the editor holds them, and the pure edits on them.
 * Millimetres, origin at the wristband's top-left, y down; X/Y is the
 * unrotated box's top-left and rotation is counter-clockwise degrees about
 * the box centre (as the engine draws it).
 *
 * Pure module: besides types it imports only the generated limits, so
 * scratch checks can load it.
 */
import { CANVAS_LIMITS } from "../../lib/ipc/bindings"
import type { T } from "../../lib/i18n"
import type { QrCaptionDto } from "../../lib/ipc/bindings"

export const BAND_WIDTH_MM = 225
export const BAND_HEIGHT_MM = 20
/** The security-cut zone at the closure end. */
export const SECURITY_CUT_MM = 25
/** The most elements a layout holds. */
export const MAX_ELEMENTS = CANVAS_LIMITS.maxElements
/** The padding of a text's automatic background. */
export const PANEL_INSET_MM = CANVAS_LIMITS.panelInsetMm

export type Font = "geistMonoBold" | "geistBold"
export type Align = "left" | "center" | "right"

export interface Color {
  c: number
  m: number
  y: number
  k: number
}

export interface Panel {
  hidden: boolean
  color: Color
  offsetXMm: number
  offsetYMm: number
  widthMm: number
  heightMm: number
}

type QrCaption = {
  x: number
  y: number
  width: number
  height: number
  sizePt: number
  font: Font
  align: Align
}

export type ElementKind =
  | {
      kind: "text"
      font: Font
      sizePt: number
      align: Align
      fit?: "content" | "panel" | null
    }
  | { kind: "qr"; caption?: QrCaption | null }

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

/** What saving accepts ([min, max], mm or pt), from the backend's rules. */
export const LIMITS = {
  x: CANVAS_LIMITS.x,
  y: CANVAS_LIMITS.y,
  width: CANVAS_LIMITS.width,
  height: CANVAS_LIMITS.height,
  qr: CANVAS_LIMITS.qr,
  sizePt: CANVAS_LIMITS.sizePt,
  panelWidth: CANVAS_LIMITS.panelWidth,
  panelHeight: CANVAS_LIMITS.panelHeight,
  panelOffset: CANVAS_LIMITS.panelOffset,
} as const

const clamp = (v: number, [min, max]: readonly [number, number]) =>
  Math.min(max, Math.max(min, v))

/** Rounds away float noise (1e-4 mm). */
export const tidy = (v: number) => Math.round(v * 10000) / 10000

/**
 * Default centered panel offset for `panelWidth × panelHeight` behind `el`
 * (including a QR caption below the symbol).
 */
export function panelBaseOffset(
  el: Pick<CanvasElement, "widthMm" | "heightMm" | "kind">,
  panelWidth: number,
  panelHeight: number
): { x: number; y: number } {
  const qrCaption = el.kind.kind === "qr" && el.kind.caption
  const contentH = qrCaption ? el.heightMm + el.widthMm / 8 : el.heightMm
  return {
    x: tidy((el.widthMm - panelWidth) / 2),
    y: tidy((contentH - panelHeight) / 2),
  }
}

export function paddedPanel(
  widthMm: number,
  heightMm: number,
  panel?: Panel
): Panel {
  return {
    hidden: panel?.hidden ?? false,
    color: panel?.color ?? WHITE,
    offsetXMm: -PANEL_INSET_MM,
    offsetYMm: -PANEL_INSET_MM,
    widthMm: tidy(clamp(widthMm + 2 * PANEL_INSET_MM, LIMITS.panelWidth)),
    heightMm: tidy(clamp(heightMm + 2 * PANEL_INSET_MM, LIMITS.panelHeight)),
  }
}

export function defaultPanelFor(
  el: Pick<CanvasElement, "widthMm" | "heightMm" | "kind">,
  panel?: Panel
): Panel {
  if (el.kind.kind === "qr" && el.kind.caption) {
    const widthMm = tidy(
      clamp(el.widthMm + 2 * PANEL_INSET_MM, LIMITS.panelWidth)
    )
    const heightMm = tidy(
      clamp(
        el.heightMm + el.widthMm / 8 + 2 * PANEL_INSET_MM,
        LIMITS.panelHeight
      )
    )
    const base = panelBaseOffset(el, widthMm, heightMm)
    return {
      hidden: panel?.hidden ?? false,
      color: panel?.color ?? WHITE,
      offsetXMm: base.x,
      offsetYMm: base.y,
      widthMm,
      heightMm,
    }
  }
  return paddedPanel(el.widthMm, el.heightMm, panel)
}

/** Match the automatic padding without changing custom or preset panels. */
export function hasPaddedPanel(el: CanvasElement): boolean {
  const panel = el.panel
  if (
    !panel ||
    (el.kind.kind === "text" &&
      el.kind.fit === "panel")
  )
    return false
  const expected = paddedPanel(el.widthMm, el.heightMm)
  return (
    panel.offsetXMm === expected.offsetXMm &&
    panel.offsetYMm === expected.offsetYMm &&
    tidy(panel.widthMm) === expected.widthMm &&
    tidy(panel.heightMm) === expected.heightMm
  )
}

/** Keeps every value within the layout limits; a QR stays square. */
export function clampElement(el: CanvasElement): CanvasElement {
  const qr = el.kind.kind === "qr"
  const width = clamp(el.widthMm, qr ? LIMITS.qr : LIMITS.width)
  return {
    ...el,
    xMm: clamp(el.xMm, LIMITS.x),
    yMm: clamp(el.yMm, LIMITS.y),
    widthMm: width,
    heightMm: qr ? width : clamp(el.heightMm, LIMITS.height),
    rotationDeg: tidy(((el.rotationDeg % 360) + 360) % 360) % 360,
    color: clampColor(el.color),
    panel: el.panel && {
      ...el.panel,
      color: clampColor(el.panel.color),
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

function clampColor({ c, m, y, k }: Color): Color {
  return {
    c: clamp(c, [0, 100]),
    m: clamp(m, [0, 100]),
    y: clamp(y, [0, 100]),
    k: clamp(k, [0, 100]),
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

/** Convert an sRGB sample using the inverse of the editor's CMYK display. */
export function rgbToCmyk(r: number, g: number, b: number): Color {
  const max = Math.max(r, g, b)
  if (max === 0) return K100
  const ink = (channel: number) => Math.round((1 - channel) * 1000) / 10
  return {
    c: ink(r / max),
    m: ink(g / max),
    y: ink(b / max),
    k: ink(max / 255),
  }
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
    hidden?: boolean
    color?: ElementLike["color"] | null
    offsetXMm: number | null
    offsetYMm: number | null
    widthMm: number | null
    heightMm: number | null
  } | null
  kind:
    | (Omit<Extract<ElementKind, { kind: "text" }>, "sizePt"> & {
        sizePt: number | null
      })
    | { kind: "qr"; caption?: QrCaptionDto | null }
  group?: string | null
}

export function fromDto(dto: ElementLike): CanvasElement {
  const n = (v: number | null) => v ?? 0
  const color = ({ c, m, y, k }: ElementLike["color"]): Color => ({
    c: n(c),
    m: n(m),
    y: n(y),
    k: n(k),
  })
  const caption = dto.kind.kind === "qr" ? dto.kind.caption : null
  return {
    id: dto.id,
    column: dto.column,
    xMm: n(dto.xMm),
    yMm: n(dto.yMm),
    widthMm: n(dto.widthMm),
    heightMm: n(dto.heightMm),
    rotationDeg: n(dto.rotationDeg),
    color: color(dto.color),
    panel: dto.panel
      ? {
          hidden: dto.panel.hidden ?? false,
          color: dto.panel.color ? color(dto.panel.color) : WHITE,
          offsetXMm: n(dto.panel.offsetXMm),
          offsetYMm: n(dto.panel.offsetYMm),
          widthMm: n(dto.panel.widthMm),
          heightMm: n(dto.panel.heightMm),
        }
      : null,
    kind:
      dto.kind.kind === "text"
        ? { ...dto.kind, sizePt: n(dto.kind.sizePt) }
        : {
            kind: "qr",
            caption: caption && {
              ...caption,
              x: n(caption.x),
              y: n(caption.y),
              width: n(caption.width),
              height: n(caption.height),
              sizePt: n(caption.sizePt),
            },
          },
    group: dto.group ?? null,
  }
}

/** A short label: "Text · Name" or "QR Code · UID". */
export const elementLabel = (el: CanvasElement, t: T) =>
  `${t(el.kind.kind === "qr" ? "canvas.qrCode" : "canvas.text")} · ${el.column}`
