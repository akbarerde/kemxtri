/**
 * The launch screen's plush toys, in the style of needle-felted wool: the
 * shapes and their colors, the body sprite (a puffy, lit volume covered in
 * felt fibers with stray fibers around its outline, drawn once per shape)
 * and the felt faces.
 */

export type ShapeKind =
  "x" | "ball" | "square" | "hexagon" | "cloud" | "pill" | "triangle"

/** How often each shape falls. The lime X is KEMXTRI's mascot. */
export const SHAPE_WEIGHTS: ReadonlyArray<[ShapeKind, number]> = [
  ["x", 0.28],
  ["ball", 0.12],
  ["square", 0.12],
  ["hexagon", 0.12],
  ["cloud", 0.12],
  ["pill", 0.12],
  ["triangle", 0.12],
]

/** Each shape's wool color. */
export const SHAPE_COLORS: Record<ShapeKind, ReadonlyArray<string>> = {
  x: ["#a3e635"],
  ball: ["#f3c22c"],
  square: ["#c972d8"],
  hexagon: ["#82b85a"],
  cloud: ["#6c9ae6"],
  pill: ["#ef5a4b"],
  triangle: ["#f2953e"],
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

/** Sprites are drawn this much sharper than shown, then scaled down. */
const SUPERSAMPLE = 2
/** Light comes from the top left, a little in front. */
const LIGHT = (() => {
  const v = { x: -0.45, y: -0.65, z: 0.62 }
  const n = Math.hypot(v.x, v.y, v.z)
  return { x: v.x / n, y: v.y / n, z: v.z / n }
})()

function rgb(hex: string): [number, number, number] {
  const n = parseInt(hex.slice(1), 16)
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255]
}

/** `color` lit by `light` (1 = as is, < 1 darker, > 1 towards white). */
function lit([r, g, b]: [number, number, number], light: number): string {
  const channel = (v: number) =>
    Math.round(
      Math.min(255, light <= 1 ? v * light : v + (255 - v) * (light - 1))
    )
  return `rgb(${channel(r)}, ${channel(g)}, ${channel(b)})`
}

function context(canvas: HTMLCanvasElement, willRead = false) {
  return canvas.getContext("2d", { willReadFrequently: willRead })
}

function newCanvas(width: number, height: number) {
  const canvas = document.createElement("canvas")
  canvas.width = Math.max(1, Math.ceil(width))
  canvas.height = Math.max(1, Math.ceil(height))
  return canvas
}

let feltTile: HTMLCanvasElement | null = null

/**
 * A seamless gray tile of tangled wool fibers. Blended over a color with
 * soft-light it reads as felt: lighter and darker fibers everywhere.
 */
function felt(): HTMLCanvasElement {
  if (feltTile) return feltTile
  const size = 320
  const tile = newCanvas(size, size)
  const ctx = context(tile)
  if (!ctx) return tile
  ctx.fillStyle = "rgb(128, 128, 128)"
  ctx.fillRect(0, 0, size, size)
  const LEVELS = 10
  const levels = Array.from({ length: LEVELS }, () => new Path2D())
  for (let i = 0; i < 22000; i++) {
    const x = Math.random() * size
    const y = Math.random() * size
    const angle = Math.random() * Math.PI * 2
    const length = 3 + Math.random() * 10
    const ex = x + Math.cos(angle) * length
    const ey = y + Math.sin(angle) * length
    const curl = (Math.random() - 0.5) * 1.1
    const mx = (x + ex) / 2 - (ey - y) * curl
    const my = (y + ey) / 2 + (ex - x) * curl
    const level = levels[Math.floor(Math.random() * LEVELS)]
    const nearEdge =
      x < length || y < length || x > size - length || y > size - length
    const offsets = nearEdge ? [-size, 0, size] : [0]
    for (const ox of offsets) {
      for (const oy of offsets) {
        level.moveTo(x + ox, y + oy)
        level.quadraticCurveTo(mx + ox, my + oy, ex + ox, ey + oy)
      }
    }
  }
  ctx.lineCap = "round"
  levels.forEach((level, i) => {
    const v = Math.round(45 + (i / (LEVELS - 1)) * 170)
    ctx.strokeStyle = `rgb(${v}, ${v}, ${v})`
    ctx.lineWidth = 0.6 + (i % 3) * 0.3
    ctx.globalAlpha = 0.5
    ctx.stroke(level)
  })
  feltTile = tile
  return tile
}

/** Covers `path` on `ctx` with felt fibers at `scale` (sprite px per tile px). */
function feltOver(ctx: CanvasRenderingContext2D, path: Path2D, scale: number) {
  const pattern = ctx.createPattern(felt(), "repeat")
  if (!pattern) return
  ctx.save()
  ctx.clip(path)
  for (const [mode, alpha] of [
    ["soft-light", 1],
    ["overlay", 0.45],
  ] as const) {
    pattern.setTransform(
      new DOMMatrix()
        .translate(Math.random() * 300, Math.random() * 300)
        .rotate(Math.random() * 360)
        .scale(scale)
    )
    ctx.globalCompositeOperation = mode
    ctx.globalAlpha = alpha
    ctx.fillStyle = pattern
    ctx.fill(path)
  }
  ctx.restore()
}

/**
 * Lights a filled silhouette as a puffy volume: its height is the
 * silhouette blurred (high in the middle, falling off to the edge), and
 * each pixel is shaded by the slope of that height. Returns the light per
 * pixel (for coloring stray fibers).
 */
function puff(
  canvas: HTMLCanvasElement,
  path: Path2D,
  color: [number, number, number],
  softness: number
): Float32Array {
  const w = canvas.width
  const h = canvas.height
  const mask = newCanvas(w, h)
  const maskCtx = context(mask, true)
  const height = newCanvas(w, h)
  const heightCtx = context(height, true)
  const ctx = context(canvas, true)
  const light = new Float32Array(w * h)
  if (!maskCtx || !heightCtx || !ctx) return light
  maskCtx.fillStyle = "#fff"
  maskCtx.fill(path)
  heightCtx.filter = `blur(${softness}px)`
  heightCtx.drawImage(mask, 0, 0)
  const m = maskCtx.getImageData(0, 0, w, h).data
  const hm = heightCtx.getImageData(0, 0, w, h).data
  const out = ctx.createImageData(w, h)
  const px = out.data
  const at = (x: number, y: number) =>
    hm[
      (Math.min(h - 1, Math.max(0, y)) * w + Math.min(w - 1, Math.max(0, x))) *
        4 +
        3
    ] / 255
  const slope = softness * 1.6
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const i = y * w + x
      const alpha = m[i * 4 + 3]
      if (alpha === 0) continue
      const top = at(x, y)
      const nx = -(at(x + 1, y) - at(x - 1, y)) * slope
      const ny = -(at(x, y + 1) - at(x, y - 1)) * slope
      const len = Math.hypot(nx, ny, 1)
      const diffuse = Math.max(0, (nx * LIGHT.x + ny * LIGHT.y + LIGHT.z) / len)
      // Ambient, diffuse, and a little occlusion where the felt curves away.
      const value = (0.58 + 0.6 * diffuse) * (0.86 + 0.14 * Math.sqrt(top))
      light[i] = value
      const channel = (c: number) =>
        Math.min(
          255,
          value <= 1 ? c * value : c + (255 - c) * (value - 1) * 0.5
        )
      px[i * 4] = channel(color[0])
      px[i * 4 + 1] = channel(color[1])
      px[i * 4 + 2] = channel(color[2])
      px[i * 4 + 3] = alpha
    }
  }
  ctx.putImageData(out, 0, 0)
  return light
}

/** Strands batched by light level, so the fibers draw in a few calls. */
class Strands {
  private static readonly LEVELS = 10
  private readonly levels = Array.from(
    { length: Strands.LEVELS },
    () => new Path2D()
  )

  add(light: number, from: Point, to: Point, curl: number) {
    const level = Math.max(
      0,
      Math.min(
        Strands.LEVELS - 1,
        Math.round(((light - 0.3) / 1.1) * (Strands.LEVELS - 1))
      )
    )
    const path = this.levels[level]
    const mx = (from.x + to.x) / 2
    const my = (from.y + to.y) / 2
    path.moveTo(from.x, from.y)
    path.quadraticCurveTo(
      mx - (to.y - from.y) * curl,
      my + (to.x - from.x) * curl,
      to.x,
      to.y
    )
  }

  stroke(
    ctx: CanvasRenderingContext2D,
    color: [number, number, number],
    width: number,
    alpha: number,
    lift: number
  ) {
    ctx.lineCap = "round"
    ctx.lineWidth = width
    ctx.globalAlpha = alpha
    this.levels.forEach((path, i) => {
      const light = 0.3 + (i / (Strands.LEVELS - 1)) * 1.1 + lift
      ctx.strokeStyle = lit(color, light)
      ctx.stroke(path)
    })
    ctx.globalAlpha = 1
  }
}

/** The supersampled drawing, scaled down once to screen pixels. */
function toScreen(
  source: HTMLCanvasElement,
  width: number,
  height: number,
  pixelRatio: number
): HTMLCanvasElement {
  const screen = newCanvas(width * pixelRatio, height * pixelRatio)
  const ctx = context(screen)
  if (!ctx) return source
  ctx.imageSmoothingQuality = "high"
  ctx.drawImage(source, 0, 0, screen.width, screen.height)
  return screen
}

/**
 * Renders a shape as a needle-felted wool toy: a puffy lit body covered in
 * felt fibers, stray fibers around its outline, and a soft contact shadow.
 * `size` is the shape's size in CSS px.
 */
export function makePlushSprite(
  outline: Outline,
  color: string,
  pixelRatio: number,
  size: number
): Sprite {
  const pad = 14 + size * 0.08
  const points = outline.flat()
  const minX = Math.min(...points.map((p) => p.x)) - pad
  const minY = Math.min(...points.map((p) => p.y)) - pad
  const maxX = Math.max(...points.map((p) => p.x)) + pad
  const maxY = Math.max(...points.map((p) => p.y)) + pad
  const width = maxX - minX
  const height = maxY - minY
  /** Sprite pixels per CSS px. */
  const k = pixelRatio * SUPERSAMPLE
  /** Fiber lengths grow with the toy. */
  const fiber = (size / 200) * k
  const base = rgb(color)
  const sprite = { originX: -minX, originY: -minY, width, height }

  const body = newCanvas(width * k, height * k)
  const ctx = context(body, true)
  if (!ctx) return { ...sprite, canvas: body }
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

  // A puffy, lit volume covered in felt fibers.
  const light = puff(body, path, base, size * 0.2 * k)
  feltOver(ctx, path, k * 0.55 * (size / 200 + 0.3))

  // Stray fibers along the outline, lit like the felt they grow from.
  const w = body.width
  const back = new Strands()
  const front = new Strands()
  for (const polygon of polygons) {
    const cx = polygon.reduce((sum, p) => sum + p.x, 0) / polygon.length
    const cy = polygon.reduce((sum, p) => sum + p.y, 0) / polygon.length
    polygon.forEach((a, i) => {
      const b = polygon[(i + 1) % polygon.length]
      const length = Math.hypot(b.x - a.x, b.y - a.y)
      if (length === 0) return
      let nx = (b.y - a.y) / length
      let ny = -(b.x - a.x) / length
      if ((a.x - cx) * nx + (a.y - cy) * ny < 0) {
        nx = -nx
        ny = -ny
      }
      const steps = Math.ceil(length / (0.9 * k))
      for (let step = 0; step < steps; step++) {
        const t = (step + Math.random()) / steps
        const x = a.x + (b.x - a.x) * t
        const y = a.y + (b.y - a.y) * t
        // Skip seams where two parts overlap (inside the X or the cloud).
        if (ctx.isPointInPath(path, x + nx * 2 * k, y + ny * 2 * k)) continue
        const depth = (1 + Math.random() * 5) * fiber
        const rx = Math.round(x - nx * depth)
        const ry = Math.round(y - ny * depth)
        const shade = light[ry * w + rx] || 0.7
        const reach = (1.5 + Math.random() * 5) * fiber
        const lean = (Math.random() - 0.5) * reach * 1.2
        const curl = (Math.random() - 0.5) * 0.9
        const tip = {
          x: x + nx * reach - ny * lean,
          y: y + ny * reach + nx * lean,
        }
        if (Math.random() < 0.45) back.add(shade, { x: rx, y: ry }, tip, curl)
        else front.add(shade, { x: rx, y: ry }, tip, curl)
      }
    })
  }
  back.stroke(ctx, base, 0.8 * k, 0.3, 0.04)
  front.stroke(ctx, base, 0.45 * k, 0.5, 0.16)

  // The finished toy over its soft contact shadow.
  const shadowed = newCanvas(body.width, body.height)
  const out = context(shadowed)
  if (!out)
    return { ...sprite, canvas: toScreen(body, width, height, pixelRatio) }
  out.shadowColor = "rgba(0, 0, 0, 0.34)"
  out.shadowBlur = 16 * k
  out.shadowOffsetY = 7 * k
  out.drawImage(body, 0, 0)

  return { ...sprite, canvas: toScreen(shadowed, width, height, pixelRatio) }
}

/** A felt eye: a pill in white or black wool, drawn once and reused. */
interface Eye {
  canvas: HTMLCanvasElement
  /** The pill's own size on the canvas (the rest is shadow room). */
  pillWidth: number
  pillHeight: number
}

const eyes = new Map<string, Eye>()

/** A pill eye `aspect` wide per 1 tall (1 = round), white or black wool. */
function eye(aspect: number, wool: "white" | "black"): Eye {
  const key = `${aspect}:${wool}`
  const cached = eyes.get(key)
  if (cached) return cached
  const pillHeight = 96
  const pillWidth = pillHeight * aspect
  const pad = 16
  const canvas = newCanvas(pillWidth + pad * 2, pillHeight + pad * 2)
  const ctx = context(canvas)
  const result = { canvas, pillWidth, pillHeight }
  eyes.set(key, result)
  if (!ctx) return result
  const path = new Path2D()
  path.roundRect(pad, pad, pillWidth, pillHeight, pillWidth / 2)
  const [highlight, middle, low] =
    wool === "white"
      ? ["#ffffff", "#f3eee4", "#d9d1c2"]
      : ["#4a4a4a", "#1e1e1e", "#0b0b0b"]
  const shading = ctx.createRadialGradient(
    pad + pillWidth * 0.35,
    pad + pillHeight * 0.3,
    1,
    pad + pillWidth * 0.5,
    pad + pillHeight * 0.55,
    Math.max(pillWidth, pillHeight) * 0.6
  )
  shading.addColorStop(0, highlight)
  shading.addColorStop(0.55, middle)
  shading.addColorStop(1, low)
  ctx.save()
  ctx.shadowColor = "rgba(0, 0, 0, 0.3)"
  ctx.shadowBlur = 6
  ctx.shadowOffsetY = 3
  ctx.fillStyle = shading
  ctx.fill(path)
  ctx.restore()
  feltOver(ctx, path, 0.5)
  return result
}

/** Draws `pill` centered on (x, y), `height` tall, turned by `angle`. */
function drawEye(
  ctx: CanvasRenderingContext2D,
  pill: Eye,
  x: number,
  y: number,
  height: number,
  angle = 0
) {
  const scale = height / pill.pillHeight
  ctx.save()
  ctx.translate(x, y)
  ctx.rotate(angle)
  ctx.drawImage(
    pill.canvas,
    (-pill.canvas.width / 2) * scale,
    (-pill.canvas.height / 2) * scale,
    pill.canvas.width * scale,
    pill.canvas.height * scale
  )
  ctx.restore()
}

export type Face =
  "bars" | "dots" | "ovals" | "slant" | "dashes" | "angry" | "button" | "wink"

export const FACES: ReadonlyArray<Face> = [
  "bars",
  "bars",
  "dots",
  "ovals",
  "slant",
  "dashes",
  "angry",
  "button",
  "wink",
]

const SIDEWAYS = Math.PI / 2

/**
 * Draws a felt face centered on the current origin; `size` is the toy's
 * size. Closed eyes (a blink) are short sideways bars.
 */
export function drawFace(
  ctx: CanvasRenderingContext2D,
  face: Face,
  size: number,
  closed: boolean
) {
  const s = size
  const bar = eye(0.34, "white")
  const round = eye(1, "white")
  if (closed) {
    drawEye(ctx, bar, -s * 0.11, 0, s * 0.15, SIDEWAYS)
    drawEye(ctx, bar, s * 0.11, 0, s * 0.15, SIDEWAYS)
    return
  }
  switch (face) {
    case "bars":
      drawEye(ctx, bar, -s * 0.1, 0, s * 0.24)
      drawEye(ctx, bar, s * 0.1, 0, s * 0.24)
      break
    case "dots":
      drawEye(ctx, round, -s * 0.12, 0, s * 0.14)
      drawEye(ctx, round, s * 0.12, 0, s * 0.14)
      break
    case "ovals":
      drawEye(ctx, eye(0.6, "white"), -s * 0.11, 0, s * 0.2)
      drawEye(ctx, eye(0.6, "white"), s * 0.11, 0, s * 0.2)
      break
    case "slant":
      drawEye(ctx, bar, -s * 0.1, -s * 0.05, s * 0.22, 1.05)
      drawEye(ctx, bar, s * 0.12, s * 0.05, s * 0.22, 1.05)
      break
    case "dashes":
      drawEye(ctx, bar, -s * 0.12, 0, s * 0.2, SIDEWAYS)
      drawEye(ctx, bar, s * 0.12, 0, s * 0.2, SIDEWAYS)
      break
    case "angry":
      drawEye(ctx, bar, -s * 0.12, 0, s * 0.19, SIDEWAYS + 0.45)
      drawEye(ctx, bar, s * 0.12, 0, s * 0.19, SIDEWAYS - 0.45)
      break
    case "button":
      drawEye(ctx, eye(1, "black"), -s * 0.15, 0, s * 0.27)
      drawEye(ctx, eye(1, "black"), s * 0.15, 0, s * 0.27)
      break
    case "wink":
      drawEye(ctx, round, -s * 0.12, 0, s * 0.14)
      drawEye(ctx, bar, s * 0.12, 0, s * 0.17, SIDEWAYS)
      break
  }
}
