/**
 * The launch screen's plush toys: the shapes, their colors, the fur
 * texture (pre-rendered once per shape into a sprite) and their faces.
 */

export type ShapeKind =
  "x" | "circle" | "triangle" | "square" | "hexagon" | "pill"

/** How often each shape falls. The lime X is KEMXTRI's mascot. */
export const SHAPE_WEIGHTS: ReadonlyArray<[ShapeKind, number]> = [
  ["x", 0.3],
  ["circle", 0.14],
  ["triangle", 0.14],
  ["square", 0.14],
  ["hexagon", 0.14],
  ["pill", 0.14],
]

/** Each shape's plush colors. */
export const SHAPE_COLORS: Record<ShapeKind, ReadonlyArray<string>> = {
  x: ["#a3e635"],
  circle: ["#8b3dff"],
  triangle: ["#ec2d8a"],
  square: ["#f26b1d"],
  hexagon: ["#1fbf6a", "#f7b82b"],
  pill: ["#f2443a"],
}

export type Point = { x: number; y: number }

/** A shape's outline: one or more convex polygons, around its center. */
export type Outline = ReadonlyArray<ReadonlyArray<Point>>

export interface Sprite {
  canvas: HTMLCanvasElement
  /** Where the shape's center is on the sprite, in CSS px. */
  originX: number
  originY: number
  /** The sprite's size in CSS px. */
  width: number
  height: number
}

/** `hex` lightened (amount > 0) or darkened (amount < 0), as rgb(). */
function shade(hex: string, amount: number): string {
  const n = parseInt(hex.slice(1), 16)
  const channel = (value: number) =>
    Math.round(
      amount >= 0 ? value + (255 - value) * amount : value * (1 + amount)
    )
  return `rgb(${channel((n >> 16) & 255)}, ${channel((n >> 8) & 255)}, ${channel(n & 255)})`
}

/** Sprites are drawn this much sharper than shown, then scaled down. */
const SUPERSAMPLE = 2
/** Fur tones, from the shadow side to the lit side. */
const TONES = 8
/** Light comes from the top left. */
const LIGHT = { x: -0.6, y: -0.8 }

/** Strands batched per tone, so the fur draws in a few calls. */
class Strands {
  readonly tones = Array.from({ length: TONES }, () => new Path2D())

  add(tone: number, from: Point, to: Point, curl: number) {
    const t = this.tones[Math.max(0, Math.min(TONES - 1, Math.round(tone)))]
    const mx = (from.x + to.x) / 2
    const my = (from.y + to.y) / 2
    const dx = to.x - from.x
    const dy = to.y - from.y
    t.moveTo(from.x, from.y)
    t.quadraticCurveTo(mx - dy * curl, my + dx * curl, to.x, to.y)
  }

  stroke(
    ctx: CanvasRenderingContext2D,
    color: string,
    width: number,
    alpha: number,
    shift = 0
  ) {
    ctx.lineWidth = width
    ctx.globalAlpha = alpha
    this.tones.forEach((path, tone) => {
      ctx.strokeStyle = shade(color, (tone / (TONES - 1)) * 0.5 - 0.22 + shift)
      ctx.stroke(path)
    })
    ctx.globalAlpha = 1
  }
}

/**
 * Renders a shape as a plush toy: a soft shadow, a shaded body with a
 * velvet texture, and layered fur along the edge that leans outwards and
 * catches the light. `size` is the shape's size in CSS px.
 */
export function makePlushSprite(
  outline: Outline,
  color: string,
  pixelRatio: number,
  size: number
): Sprite {
  const pad = 12 + size * 0.07
  const points = outline.flat()
  const minX = Math.min(...points.map((p) => p.x)) - pad
  const minY = Math.min(...points.map((p) => p.y)) - pad
  const maxX = Math.max(...points.map((p) => p.x)) + pad
  const maxY = Math.max(...points.map((p) => p.y)) + pad
  const width = maxX - minX
  const height = maxY - minY
  /** Device pixels per CSS px on the sprite. */
  const k = pixelRatio * SUPERSAMPLE
  /** Fur lengths grow with the toy. */
  const fur = (size / 150) * k

  const canvas = document.createElement("canvas")
  canvas.width = Math.ceil(width * k)
  canvas.height = Math.ceil(height * k)
  const ctx = canvas.getContext("2d")
  const sprite = { canvas, originX: -minX, originY: -minY, width, height }
  if (!ctx) return sprite

  // Everything below is in sprite pixels.
  const polygons = outline.map((polygon) =>
    polygon.map((p) => ({ x: (p.x - minX) * k, y: (p.y - minY) * k }))
  )
  const path = new Path2D()
  for (const polygon of polygons) {
    polygon.forEach((p, i) => {
      if (i === 0) path.moveTo(p.x, p.y)
      else path.lineTo(p.x, p.y)
    })
    path.closePath()
  }
  const w = canvas.width
  const h = canvas.height
  const cx = -minX * k
  const cy = -minY * k
  /** 0 at the bottom, TONES - 1 at the top, a little noisy. */
  const toneAt = (y: number, lift = 0) =>
    (1 - y / h) * (TONES - 1) + lift + (Math.random() - 0.5) * 2

  // Contact shadow, then a fuzzy halo in the body's own color.
  ctx.save()
  ctx.shadowColor = "rgba(0, 0, 0, 0.32)"
  ctx.shadowBlur = 14 * k
  ctx.shadowOffsetY = 6 * k
  ctx.fillStyle = shade(color, -0.1)
  ctx.fill(path)
  ctx.shadowColor = color
  ctx.shadowBlur = 5 * fur
  ctx.shadowOffsetY = 0
  ctx.fill(path)
  ctx.restore()

  // Volume: a lit top left, a deeper underside, a soft core glow.
  const radius = Math.max(w, h) / 2
  const light = ctx.createRadialGradient(
    w * 0.36,
    h * 0.28,
    radius * 0.04,
    w * 0.5,
    h * 0.55,
    radius
  )
  light.addColorStop(0, shade(color, 0.42))
  light.addColorStop(0.45, shade(color, 0.08))
  light.addColorStop(0.8, shade(color, -0.12))
  light.addColorStop(1, shade(color, -0.38))
  ctx.fillStyle = light
  ctx.fill(path)

  // Velvet: dense short strands combed outwards from the middle.
  const velvet = new Strands()
  const samples = Math.round((w * h) / (2.2 * k * k))
  for (let i = 0; i < samples; i++) {
    const x = Math.random() * w
    const y = Math.random() * h
    if (!ctx.isPointInPath(path, x, y)) continue
    const angle = Math.atan2(y - cy, x - cx) + (Math.random() - 0.5) * 1.4
    const length = (1.2 + Math.random() * 2.2) * fur
    velvet.add(
      toneAt(y),
      { x, y },
      { x: x + Math.cos(angle) * length, y: y + Math.sin(angle) * length },
      (Math.random() - 0.5) * 0.6
    )
  }
  ctx.lineCap = "round"
  velvet.stroke(ctx, color, 0.55 * k, 0.28)
  velvet.stroke(ctx, color, 0.35 * k, 0.22, 0.12)

  // Edge fur: strands rooted just inside the outline, leaning outwards
  // along its normal; lit strands on the top left, darker below.
  const back = new Strands()
  const front = new Strands()
  for (const polygon of polygons) {
    const mx = polygon.reduce((sum, p) => sum + p.x, 0) / polygon.length
    const my = polygon.reduce((sum, p) => sum + p.y, 0) / polygon.length
    polygon.forEach((a, i) => {
      const b = polygon[(i + 1) % polygon.length]
      const length = Math.hypot(b.x - a.x, b.y - a.y)
      if (length === 0) return
      let nx = (b.y - a.y) / length
      let ny = -(b.x - a.x) / length
      if ((a.x - mx) * nx + (a.y - my) * ny < 0) {
        nx = -nx
        ny = -ny
      }
      const facing = nx * LIGHT.x + ny * LIGHT.y
      const steps = Math.ceil(length / (0.45 * k))
      for (let step = 0; step < steps; step++) {
        const t = (step + Math.random()) / steps
        const x = a.x + (b.x - a.x) * t
        const y = a.y + (b.y - a.y) * t
        // Skip seams where two parts overlap (the X's crossing).
        if (ctx.isPointInPath(path, x + nx * 2 * k, y + ny * 2 * k)) continue
        const root = Math.random() * 5 * fur
        const reach = (2.5 + Math.random() * 5.5) * fur
        const lean = (Math.random() - 0.5) * reach * 0.9
        const from = { x: x - nx * root, y: y - ny * root }
        const to = {
          x: x + nx * reach - ny * lean,
          y: y + ny * reach + nx * lean,
        }
        const curl = (Math.random() - 0.5) * 0.5
        const tone = toneAt(y, facing * 2.2)
        if (Math.random() < 0.5) back.add(tone - 1, from, to, curl)
        else front.add(tone, from, to, curl)
      }
    })
  }
  back.stroke(ctx, color, 1.1 * k, 0.45, -0.06)
  front.stroke(ctx, color, 0.6 * k, 0.75, 0.05)

  // Scale the supersampled drawing down once, smoothly, to screen pixels:
  // drawing it every frame then costs no resampling.
  const screen = document.createElement("canvas")
  screen.width = Math.ceil(width * pixelRatio)
  screen.height = Math.ceil(height * pixelRatio)
  const out = screen.getContext("2d")
  if (!out) return sprite
  out.imageSmoothingQuality = "high"
  out.drawImage(canvas, 0, 0, screen.width, screen.height)
  return { ...sprite, canvas: screen }
}

export type Face = "dots" | "ovals" | "bars" | "dashes" | "angry" | "wink"

export const FACES: ReadonlyArray<Face> = [
  "dots",
  "ovals",
  "bars",
  "dashes",
  "angry",
  "wink",
]

const EYE = "#f6f2ea"

function pill(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  width: number,
  height: number,
  angle = 0
) {
  ctx.save()
  ctx.translate(x, y)
  ctx.rotate(angle)
  ctx.beginPath()
  ctx.roundRect(
    -width / 2,
    -height / 2,
    width,
    height,
    Math.min(width, height) / 2
  )
  ctx.fill()
  ctx.restore()
}

/**
 * Draws a face centered on the current origin; `size` is the shape's size.
 * Closed eyes (a blink) are short lines.
 */
export function drawFace(
  ctx: CanvasRenderingContext2D,
  face: Face,
  size: number,
  closed: boolean
) {
  // Eyes are a little larger than life, like on a plush toy.
  const s = size * 1.3
  const gap = s * 0.13
  ctx.save()
  ctx.fillStyle = EYE
  ctx.shadowColor = "rgba(0, 0, 0, 0.28)"
  ctx.shadowBlur = s * 0.04
  ctx.shadowOffsetY = s * 0.015
  if (closed) {
    pill(ctx, -gap, 0, s * 0.16, s * 0.05)
    pill(ctx, gap, 0, s * 0.16, s * 0.05)
  } else {
    switch (face) {
      case "dots":
        pill(ctx, -gap, 0, s * 0.15, s * 0.15)
        pill(ctx, gap, 0, s * 0.15, s * 0.15)
        break
      case "ovals":
        pill(ctx, -gap * 0.85, 0, s * 0.11, s * 0.2)
        pill(ctx, gap * 0.85, 0, s * 0.11, s * 0.2)
        break
      case "bars":
        pill(ctx, -gap * 0.85, 0, s * 0.09, s * 0.3, 0.12)
        pill(ctx, gap * 0.85, 0, s * 0.09, s * 0.3, 0.12)
        break
      case "dashes":
        pill(ctx, -gap, 0, s * 0.2, s * 0.07)
        pill(ctx, gap, 0, s * 0.2, s * 0.07)
        break
      case "angry":
        pill(ctx, -gap, 0, s * 0.18, s * 0.07, 0.45)
        pill(ctx, gap, 0, s * 0.18, s * 0.07, -0.45)
        break
      case "wink":
        pill(ctx, -gap, 0, s * 0.15, s * 0.15)
        pill(ctx, gap, 0, s * 0.18, s * 0.06)
        break
    }
  }
  ctx.restore()
}
