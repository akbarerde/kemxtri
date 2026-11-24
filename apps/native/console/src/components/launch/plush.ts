/**
 * The launch screen's plush toys: fluffy pom-pom shapes with glossy cream
 * eyes. Each shape's body sprite (a puffy lit volume covered in fine fur,
 * with long backlit fur around its outline) is drawn once and reused.
 */

export type ShapeKind =
  "x" | "square" | "hexagon" | "ball" | "triangle" | "pill"

/** How often each shape falls. The lime X is KEMXTRI's mascot. */
export const SHAPE_WEIGHTS: ReadonlyArray<[ShapeKind, number]> = [
  ["x", 0.26],
  ["square", 0.16],
  ["hexagon", 0.18],
  ["ball", 0.13],
  ["triangle", 0.14],
  ["pill", 0.13],
]

/** Each shape's fur colors. */
export const SHAPE_COLORS: Record<ShapeKind, ReadonlyArray<string>> = {
  x: ["#a3e635"],
  square: ["#f26a0c"],
  hexagon: ["#1eb96b", "#f6b31c"],
  ball: ["#8a3ef2"],
  triangle: ["#e6278c"],
  pill: ["#f2403a"],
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
const SUPERSAMPLE = 1.5
/** Light comes from the top left, a little in front. */
const LIGHT = (() => {
  const v = { x: -0.45, y: -0.65, z: 0.62 }
  const n = Math.hypot(v.x, v.y, v.z)
  return { x: v.x / n, y: v.y / n, z: v.z / n }
})()

type Rgb = [number, number, number]

function rgb(hex: string): Rgb {
  const n = parseInt(hex.slice(1), 16)
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255]
}

/** `color` lit by `light` (1 = as is, < 1 darker, > 1 towards white). */
function lit([r, g, b]: Rgb, light: number): string {
  const channel = (v: number) =>
    Math.round(
      Math.max(
        0,
        Math.min(255, light <= 1 ? v * light : v + (255 - v) * (light - 1))
      )
    )
  return `rgb(${channel(r)}, ${channel(g)}, ${channel(b)})`
}

function newCanvas(width: number, height: number) {
  const canvas = document.createElement("canvas")
  canvas.width = Math.max(1, Math.ceil(width))
  canvas.height = Math.max(1, Math.ceil(height))
  return canvas
}

function context(canvas: HTMLCanvasElement, willRead = false) {
  return canvas.getContext("2d", { willReadFrequently: willRead })
}

let furTile: HTMLCanvasElement | null = null

/**
 * A seamless gray tile of fine fur strands. Blended over a color it reads
 * as fur everywhere on the body: lighter tips over darker roots.
 */
function fur(): HTMLCanvasElement {
  if (furTile) return furTile
  const size = 320
  const tile = newCanvas(size, size)
  const ctx = context(tile)
  if (!ctx) return tile
  ctx.fillStyle = "rgb(128, 128, 128)"
  ctx.fillRect(0, 0, size, size)
  const LEVELS = 10
  const levels = Array.from({ length: LEVELS }, () => new Path2D())
  for (let i = 0; i < 30000; i++) {
    const x = Math.random() * size
    const y = Math.random() * size
    const angle = Math.random() * Math.PI * 2
    const length = 5 + Math.random() * 12
    const ex = x + Math.cos(angle) * length
    const ey = y + Math.sin(angle) * length
    const curl = (Math.random() - 0.5) * 0.5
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
    const v = Math.round(40 + (i / (LEVELS - 1)) * 185)
    ctx.strokeStyle = `rgb(${v}, ${v}, ${v})`
    ctx.lineWidth = 0.55 + (i % 3) * 0.2
    ctx.globalAlpha = 0.55
    ctx.stroke(level)
  })
  furTile = tile
  return tile
}

/** Covers `path` with fine fur at `scale` (sprite px per tile px). */
function furOver(ctx: CanvasRenderingContext2D, path: Path2D, scale: number) {
  const pattern = ctx.createPattern(fur(), "repeat")
  if (!pattern) return
  ctx.save()
  ctx.clip(path)
  for (const [mode, alpha] of [
    ["soft-light", 1],
    ["overlay", 0.5],
    ["soft-light", 0.7],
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
 * Lights a silhouette as a puffy volume: its height is the silhouette
 * blurred (high in the middle, falling off to the edge), each pixel shaded
 * by the slope. Returns the light per pixel, for coloring the outer fur.
 */
function puff(
  canvas: HTMLCanvasElement,
  path: Path2D,
  color: Rgb,
  softness: number
): Float32Array {
  const w = canvas.width
  const h = canvas.height
  const mask = newCanvas(w, h)
  const maskCtx = context(mask, true)
  const height = newCanvas(w, h)
  const heightCtx = context(height, true)
  const ctx = context(canvas)
  const light = new Float32Array(w * h)
  if (!maskCtx || !heightCtx || !ctx) return light
  maskCtx.fillStyle = "#fff"
  maskCtx.fill(path)
  // A wide blur is slow at full size: blur a smaller copy, then scale it
  // back up smoothly (the height map has no fine detail to lose). All on
  // the CPU, so reading it back never waits for the GPU.
  const shrink = Math.max(1, softness / 14)
  const small = newCanvas(w / shrink, h / shrink)
  const smallCtx = context(small, true)
  if (smallCtx) {
    smallCtx.filter = `blur(${softness / shrink}px)`
    smallCtx.drawImage(mask, 0, 0, small.width, small.height)
    heightCtx.imageSmoothingQuality = "high"
    heightCtx.drawImage(small, 0, 0, w, h)
  }
  const m = maskCtx.getImageData(0, 0, w, h).data
  const hm = heightCtx.getImageData(0, 0, w, h).data
  const out = ctx.createImageData(w, h)
  const px = out.data
  const [r, g, b] = color
  const slope = (softness * 1.6) / 255
  for (let y = 0; y < h; y++) {
    const up = y > 0 ? -w : 0
    const down = y < h - 1 ? w : 0
    for (let x = 0; x < w; x++) {
      const i = y * w + x
      const alpha = m[i * 4 + 3]
      if (alpha === 0) continue
      const left = x > 0 ? i - 1 : i
      const right = x < w - 1 ? i + 1 : i
      const nx = -(hm[right * 4 + 3] - hm[left * 4 + 3]) * slope
      const ny = -(hm[(i + down) * 4 + 3] - hm[(i + up) * 4 + 3]) * slope
      const len = Math.sqrt(nx * nx + ny * ny + 1)
      const diffuse = Math.max(0, (nx * LIGHT.x + ny * LIGHT.y + LIGHT.z) / len)
      const top = hm[i * 4 + 3] / 255
      const value = (0.7 + 0.5 * diffuse) * (0.88 + 0.12 * Math.sqrt(top))
      light[i] = value
      const o = i * 4
      if (value <= 1) {
        px[o] = r * value
        px[o + 1] = g * value
        px[o + 2] = b * value
      } else {
        const lift = (value - 1) * 0.45
        px[o] = r + (255 - r) * lift
        px[o + 1] = g + (255 - g) * lift
        px[o + 2] = b + (255 - b) * lift
      }
      px[o + 3] = alpha
    }
  }
  ctx.putImageData(out, 0, 0)
  return light
}

/** Strands batched by light level, so the fur draws in a few calls. */
class Strands {
  private static readonly LEVELS = 12
  private readonly levels = Array.from(
    { length: Strands.LEVELS },
    () => new Path2D()
  )

  add(light: number, from: Point, to: Point, curl: number) {
    const level = Math.max(
      0,
      Math.min(
        Strands.LEVELS - 1,
        Math.round(((light - 0.3) / 1.2) * (Strands.LEVELS - 1))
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
    color: Rgb,
    width: number,
    alpha: number,
    lift: number
  ) {
    ctx.lineCap = "round"
    ctx.lineWidth = width
    ctx.globalAlpha = alpha
    this.levels.forEach((path, i) => {
      const light = 0.3 + (i / (Strands.LEVELS - 1)) * 1.2 + lift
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
 * Renders a shape as a fluffy pom-pom toy: a puffy lit body covered in
 * fine fur, a dense ring of long fur along the outline whose tips catch
 * the light, a soft fuzzy glow, and a contact shadow. `size` is the toy's
 * size in CSS px.
 */
export function makePlushSprite(
  outline: Outline,
  color: string,
  pixelRatio: number,
  size: number
): Sprite {
  const pad = 12 + size * 0.14
  const points = outline.flat()
  const minX = Math.min(...points.map((p) => p.x)) - pad
  const minY = Math.min(...points.map((p) => p.y)) - pad
  const maxX = Math.max(...points.map((p) => p.x)) + pad
  const maxY = Math.max(...points.map((p) => p.y)) + pad
  const width = maxX - minX
  const height = maxY - minY
  /** Sprite pixels per CSS px. */
  const k = pixelRatio * SUPERSAMPLE
  /** Fur lengths grow with the toy. */
  const strand = (size / 180) * k
  const base = rgb(color)
  const sprite = { originX: -minX, originY: -minY, width, height }

  const body = newCanvas(width * k, height * k)
  const ctx = context(body)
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

  // A puffy, lit volume covered in fine fur.
  const light = puff(body, path, base, size * 0.2 * k)
  furOver(ctx, path, k * 0.42 * (size / 180))

  // Long fur all around the outline: darker underfur, lit strands, and
  // bright tips where the light catches them from behind.
  const w = body.width
  const under = new Strands()
  const coat = new Strands()
  const tips = new Strands()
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
      const steps = Math.ceil(length / (0.35 * k))
      for (let step = 0; step < steps; step++) {
        const t = (step + Math.random()) / steps
        const x = a.x + (b.x - a.x) * t
        const y = a.y + (b.y - a.y) * t
        // Skip seams where two parts overlap (inside the X).
        if (ctx.isPointInPath(path, x + nx * 2 * k, y + ny * 2 * k)) continue
        const depth = (1 + Math.random() * 9) * strand
        const rx = Math.round(x - nx * depth)
        const ry = Math.round(y - ny * depth)
        const shade = light[ry * w + rx] || 0.8
        const reach = (3 + Math.random() * 10) * strand
        const lean = (Math.random() - 0.5) * reach * 0.9
        const curl = (Math.random() - 0.5) * 0.45
        const tip = {
          x: x + nx * reach - ny * lean,
          y: y + ny * reach + nx * lean,
        }
        const roll = Math.random()
        const strands = roll < 0.35 ? under : roll < 0.8 ? coat : tips
        strands.add(shade, { x: rx, y: ry }, tip, curl)
      }
    })
  }
  under.stroke(ctx, base, 1 * k, 0.28, 0.08)
  coat.stroke(ctx, base, 0.55 * k, 0.5, 0.2)
  tips.stroke(ctx, base, 0.36 * k, 0.65, 0.45)

  // A soft fuzzy glow behind the fur, then the toy over a contact shadow.
  // Both are soft, so they are added at screen size (much faster).
  const screen = toScreen(body, width, height, pixelRatio)
  const finished = newCanvas(screen.width, screen.height)
  const out = context(finished)
  if (!out) return { ...sprite, canvas: screen }
  out.save()
  out.shadowColor = "rgba(0, 0, 0, 0.4)"
  out.shadowBlur = 14 * pixelRatio
  out.shadowOffsetY = 6 * pixelRatio
  out.drawImage(screen, 0, 0)
  out.restore()
  out.save()
  out.globalAlpha = 0.35
  out.filter = `blur(${(3 * strand) / SUPERSAMPLE}px)`
  out.globalCompositeOperation = "destination-over"
  out.drawImage(screen, 0, 0)
  out.restore()

  return { ...sprite, canvas: finished }
}

/** A glossy cream eye: a capsule drawn once and reused at any size. */
interface Eye {
  canvas: HTMLCanvasElement
  /** The capsule's own size on the canvas (the rest is shadow room). */
  capsuleWidth: number
  capsuleHeight: number
}

const eyes = new Map<number, Eye>()

/** A capsule eye `aspect` wide per 1 tall (1 = round). */
function eye(aspect: number): Eye {
  const cached = eyes.get(aspect)
  if (cached) return cached
  const capsuleHeight = 96
  const capsuleWidth = capsuleHeight * aspect
  const pad = 14
  const canvas = newCanvas(capsuleWidth + pad * 2, capsuleHeight + pad * 2)
  const result = { canvas, capsuleWidth, capsuleHeight }
  eyes.set(aspect, result)
  const ctx = context(canvas)
  if (!ctx) return result
  const path = new Path2D()
  path.roundRect(pad, pad, capsuleWidth, capsuleHeight, capsuleWidth / 2)
  const body = ctx.createLinearGradient(0, pad, 0, pad + capsuleHeight)
  body.addColorStop(0, "#fffaf0")
  body.addColorStop(0.6, "#f3ead6")
  body.addColorStop(1, "#d8cbb0")
  ctx.save()
  ctx.shadowColor = "rgba(0, 0, 0, 0.35)"
  ctx.shadowBlur = 6
  ctx.shadowOffsetY = 3
  ctx.fillStyle = body
  ctx.fill(path)
  ctx.restore()
  // A soft gloss on the upper left.
  ctx.save()
  ctx.clip(path)
  const gloss = ctx.createRadialGradient(
    pad + capsuleWidth * 0.3,
    pad + Math.min(capsuleWidth, capsuleHeight) * 0.3,
    1,
    pad + capsuleWidth * 0.3,
    pad + Math.min(capsuleWidth, capsuleHeight) * 0.3,
    Math.min(capsuleWidth, capsuleHeight) * 0.55
  )
  gloss.addColorStop(0, "rgba(255, 255, 255, 0.85)")
  gloss.addColorStop(1, "rgba(255, 255, 255, 0)")
  ctx.fillStyle = gloss
  ctx.fill(path)
  ctx.restore()
  return result
}

/** Draws a capsule eye centered on (x, y), `height` tall, turned by `angle`. */
function drawEye(
  ctx: CanvasRenderingContext2D,
  aspect: number,
  x: number,
  y: number,
  height: number,
  angle = 0
) {
  const capsule = eye(aspect)
  const scale = height / capsule.capsuleHeight
  ctx.save()
  ctx.translate(x, y)
  ctx.rotate(angle)
  ctx.drawImage(
    capsule.canvas,
    (-capsule.canvas.width / 2) * scale,
    (-capsule.canvas.height / 2) * scale,
    capsule.canvas.width * scale,
    capsule.canvas.height * scale
  )
  ctx.restore()
}

export type Face =
  "pills" | "dots" | "pillDash" | "vee" | "slits" | "pillDot" | "dashes"

/** The faces each shape usually wears (others now and then). */
export const SHAPE_FACES: Record<ShapeKind, ReadonlyArray<Face>> = {
  x: ["pills", "dots", "pillDot"],
  square: ["vee", "pills", "vee"],
  hexagon: ["pillDash", "dots", "pills"],
  ball: ["pillDot", "pills", "dashes"],
  triangle: ["slits", "dashes"],
  pill: ["dashes", "dots", "pills"],
}

const SIDEWAYS = Math.PI / 2
const PILL = 0.34

/**
 * Draws a face centered on the current origin; `size` is the toy's size.
 * Closed eyes (a blink) are short sideways capsules.
 */
export function drawFace(
  ctx: CanvasRenderingContext2D,
  face: Face,
  size: number,
  closed: boolean
) {
  const s = size
  if (closed) {
    drawEye(ctx, PILL, -s * 0.11, s * 0.02, s * 0.12, SIDEWAYS)
    drawEye(ctx, PILL, s * 0.11, s * 0.02, s * 0.12, SIDEWAYS)
    return
  }
  switch (face) {
    case "pills":
      drawEye(ctx, PILL, -s * 0.1, 0, s * 0.27)
      drawEye(ctx, PILL, s * 0.1, 0, s * 0.27)
      break
    case "dots":
      drawEye(ctx, 1, -s * 0.12, 0, s * 0.15)
      drawEye(ctx, 1, s * 0.12, 0, s * 0.15)
      break
    case "pillDash":
      drawEye(ctx, PILL, -s * 0.12, 0, s * 0.22)
      drawEye(ctx, PILL, s * 0.08, -s * 0.02, s * 0.2, SIDEWAYS)
      break
    case "vee":
      drawEye(ctx, PILL, -s * 0.11, 0, s * 0.2, -0.5)
      drawEye(ctx, PILL, s * 0.11, 0, s * 0.2, 0.5)
      break
    case "slits":
      drawEye(ctx, PILL, -s * 0.12, s * 0.02, s * 0.13, SIDEWAYS + 0.3)
      drawEye(ctx, PILL, s * 0.12, s * 0.02, s * 0.13, SIDEWAYS - 0.3)
      break
    case "pillDot":
      drawEye(ctx, PILL, -s * 0.09, 0, s * 0.22)
      drawEye(ctx, 1, s * 0.1, s * 0.01, s * 0.1)
      break
    case "dashes":
      drawEye(ctx, PILL, -s * 0.11, 0, s * 0.13, SIDEWAYS)
      drawEye(ctx, PILL, s * 0.11, 0, s * 0.13, SIDEWAYS)
      break
  }
}
