/**
 * The launch screen's plush toys: needle-felted wool shapes with felted
 * eyes. Each shape's body sprite (a rounded wool volume lit per pixel, with
 * every fiber catching the light and a fuzzy halo of loose fibers) is drawn
 * once and reused.
 */

/** The toys' shapes. The X is KEMXTRI's mascot, and only the mascot. */
export type ShapeKind =
  | "x"
  | "circle"
  | "oval"
  | "squircle"
  | "pill"
  | "triangle"
  | "hexagon"
  | "cloud"
  | "square"
  | "diamond"
  | "pentagon"

/** The mascot: the X in KEMXTRI's lime. */
export const MASCOT: { kind: ShapeKind; color: string } = {
  kind: "x",
  color: "#a3e635",
}

/** The other toys take any of these shapes, any eyes and any color. */
export const TOY_SHAPES: ReadonlyArray<ShapeKind> = [
  "circle",
  "oval",
  "squircle",
  "pill",
  "triangle",
  "hexagon",
  "cloud",
  "square",
  "diamond",
  "pentagon",
]

/** The toys' bright wool colors (lime is the mascot's own). */
export const TOY_COLORS: ReadonlyArray<string> = [
  "#ff4d4d", // red
  "#ff7a59", // coral
  "#ff9a1f", // orange
  "#ffc21a", // yellow
  "#ffe14d", // lemon
  "#2ed47a", // green
  "#4fe0b0", // mint
  "#1cc7b5", // teal
  "#2fd0f5", // aqua
  "#4ab8ff", // sky
  "#4d8dff", // blue
  "#6f6bff", // indigo
  "#a066ff", // violet
  "#f04fc0", // magenta
  "#ff7eb3", // pink
  "#ff4f8b", // rose
]

export type Point = { x: number; y: number }

/** A shape's outline: one or more convex polygons, around its center. */
export type Outline = ReadonlyArray<ReadonlyArray<Point>>

/**
 * The light from the side, as one layer per direction it can come from
 * (as seen by the turned toy): each brightens the slopes facing the light
 * (a pale tint) and darkens those facing away (a deep one).
 */
export interface SideLight {
  layers: Array<HTMLCanvasElement>
  /** Where the layers sit on the sprite (just the body), in CSS px. */
  x: number
  y: number
  width: number
  height: number
}

/** Frees a canvas's memory now rather than whenever it is collected. */
function release(canvas: HTMLCanvasElement) {
  canvas.width = 0
  canvas.height = 0
}

export interface Sprite {
  canvas: HTMLCanvasElement
  /** Where the shape's center is on the sprite, in CSS px. */
  originX: number
  originY: number
  /** The sprite's size in CSS px. */
  width: number
  height: number
  /** Added when drawn, so the light stays put as the toy turns. */
  light: SideLight | null
}

/** Sprites are drawn this much sharper than shown, then scaled down. */
const SUPERSAMPLE = 1.5

type Vec3 = { x: number; y: number; z: number }

function unit(x: number, y: number, z: number): Vec3 {
  const n = Math.hypot(x, y, z)
  return { x: x / n, y: y / n, z: z / n }
}

/** Light comes from the top left, a little in front. */
const LIGHT = unit(-0.42, -0.62, 0.66)
/** The light's direction across the screen. */
const SIDE = (() => {
  const n = Math.hypot(LIGHT.x, LIGHT.y)
  return { x: LIGHT.x / n, y: LIGHT.y / n }
})()
/** How strongly slopes catch, or turn away from, the side light. */
const SIDE_GAIN = 1.0
const SIDE_STRENGTH = 0.55
/** The side light is ready for this many directions around the toy. */
const SIDE_STEPS = 24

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

const clamp01 = (v: number) => (v < 0 ? 0 : v > 1 ? 1 : v)

/** Wool fibers as a seamless tile of tiny bumps that catch the light. */
interface Felt {
  size: number
  /** Height per pixel, -0.5 to 0.5. */
  height: Float32Array
  /** Its slope across and down. */
  dx: Float32Array
  dy: Float32Array
}

const felts = new Map<number, Felt>()

/** Felt for drawing at `k` sprite px per CSS px. */
function felt(k: number): Felt {
  const cached = felts.get(k)
  if (cached) return cached
  const size = Math.round(220 * k)
  const result: Felt = {
    size,
    height: new Float32Array(size * size),
    dx: new Float32Array(size * size),
    dy: new Float32Array(size * size),
  }
  felts.set(k, result)
  const tile = newCanvas(size, size)
  const ctx = context(tile, true)
  if (!ctx) return result
  ctx.fillStyle = "rgb(128, 128, 128)"
  ctx.fillRect(0, 0, size, size)
  const LEVELS = 8
  const levels = Array.from({ length: LEVELS }, () => new Path2D())
  for (let i = 0; i < 18000; i++) {
    const x = Math.random() * size
    const y = Math.random() * size
    const length = (3 + Math.random() * 8) * k
    const angle = Math.random() * Math.PI * 2
    const ex = x + Math.cos(angle) * length
    const ey = y + Math.sin(angle) * length
    // Wool curls: each fiber bends one way or the other.
    const bend = (Math.random() - 0.5) * 1.2
    const mx = (x + ex) / 2 - (ey - y) * bend
    const my = (y + ey) / 2 + (ex - x) * bend
    const level = levels[Math.floor(Math.random() * LEVELS)]
    const reach = length * 1.6
    const nearEdge =
      x < reach || y < reach || x > size - reach || y > size - reach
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
    const v = Math.round(30 + (i / (LEVELS - 1)) * 196)
    ctx.strokeStyle = `rgb(${v}, ${v}, ${v})`
    ctx.lineWidth = (0.5 + (i % 3) * 0.2) * k
    ctx.globalAlpha = 0.5
    ctx.stroke(level)
  })
  const data = ctx.getImageData(0, 0, size, size).data
  const { height, dx, dy } = result
  for (let i = 0; i < size * size; i++) height[i] = data[i * 4] / 255 - 0.5
  for (let y = 0; y < size; y++) {
    const row = y * size
    const up = ((y + size - 1) % size) * size
    const down = ((y + 1) % size) * size
    for (let x = 0; x < size; x++) {
      const left = (x + size - 1) % size
      const right = (x + 1) % size
      dx[row + x] = (height[row + right] - height[row + left]) / 2
      dy[row + x] = (height[down + x] - height[up + x]) / 2
    }
  }
  return result
}

/** One box blur pass along rows or columns; outside the grid is empty. */
function boxPass(
  src: Float32Array,
  dst: Float32Array,
  w: number,
  h: number,
  radius: number,
  horizontal: boolean
) {
  const length = horizontal ? w : h
  const lines = horizontal ? h : w
  const step = horizontal ? 1 : w
  const lineStep = horizontal ? w : 1
  const scale = 1 / (radius * 2 + 1)
  for (let line = 0; line < lines; line++) {
    const base = line * lineStep
    let sum = 0
    for (let j = 0; j <= radius && j < length; j++) sum += src[base + j * step]
    for (let j = 0; j < length; j++) {
      dst[base + j * step] = sum * scale
      const add = j + radius + 1
      const remove = j - radius
      if (add < length) sum += src[base + add * step]
      if (remove >= 0) sum -= src[base + remove * step]
    }
  }
}

/** A Gaussian blur of about `sigma` grid cells (three box passes). */
function gaussian(
  src: Float32Array,
  w: number,
  h: number,
  sigma: number
): Float32Array {
  const radius = Math.max(1, Math.round(sigma - 0.5))
  let a = Float32Array.from(src)
  let b = new Float32Array(src.length)
  for (const horizontal of [true, true, true, false, false, false]) {
    boxPass(a, b, w, h, radius, horizontal)
    ;[a, b] = [b, a]
  }
  return a
}

/** Bilinear sample of a grid at cell `a` (top left) and fractions fx, fy. */
function bilinear(
  f: Float32Array,
  a: number,
  gw: number,
  fx: number,
  fy: number
) {
  const top = f[a] + (f[a + 1] - f[a]) * fx
  const bottom = f[a + gw] + (f[a + gw + 1] - f[a + gw]) * fx
  return top + (bottom - top) * fy
}

/** Fibers batched by light level, so they draw in a few calls. */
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

/** How a piece of felt is shaped and how fuzzy it is (sizes in sprite px). */
interface Look {
  /** How wide its rounded-off edge is. */
  bevel: number
  /** How far in from the edge the whole piece keeps bulging. */
  dome: number
  /** How strongly the fibers catch the light (0 = smooth). */
  bump: number
  /** How long the loose fibers around the edge are. */
  fuzz: number
  /** Loose fibers per px of edge. */
  fuzzDensity: number
  /** Fibers lying across the surface, per px of area. */
  surface: number
}

/**
 * Draws `path` on `canvas` as a piece of needle-felted wool: rounded off,
 * lit per pixel as a bulging volume whose fibers each catch the light, with
 * loose fibers standing out all around it and lying across it.
 */
function feltPiece(
  canvas: HTMLCanvasElement,
  path: Path2D,
  color: Rgb,
  k: number,
  look: Look,
  sideLit = false
): Slopes | null {
  const w = canvas.width
  const h = canvas.height
  const ctx = context(canvas)
  if (!ctx) return null

  // The smooth fields live on a coarse grid (they have no fine detail):
  // the shape blurred a little (its rounded edge) and a lot (its bulge).
  const cell = Math.max(1, Math.round(look.bevel / 6))
  const gw = Math.ceil(w / cell) + 1
  const gh = Math.ceil(h / cell) + 1
  const low = newCanvas(gw, gh)
  const lowCtx = context(low, true)
  if (!lowCtx) return null
  lowCtx.scale(1 / cell, 1 / cell)
  lowCtx.fill(path)
  const coverage = lowCtx.getImageData(0, 0, gw, gh).data
  const n = gw * gh
  const mask = new Float32Array(n)
  for (let i = 0; i < n; i++) mask[i] = coverage[i * 4 + 3] / 255
  const edge = gaussian(mask, gw, gh, look.bevel / 2 / cell)
  const bulge = gaussian(mask, gw, gh, look.dome / cell)
  const height = new Float32Array(n)
  const ambient = new Float32Array(n)
  for (let i = 0; i < n; i++) {
    // A quarter-round edge, then a gentle swell towards the middle.
    const t = clamp01((edge[i] - 0.5) * 2)
    const round = Math.sqrt(1 - (1 - t) * (1 - t))
    // A rounded swell like a pebble's, not a flat cushion (smooth all
    // the way into the corners).
    const b = 1 - bulge[i]
    const swell = 1 - b * b
    height[i] = round * look.bevel * 0.45 + swell * look.dome * 2.8
    // Less light reaches the edges and thin parts.
    ambient[i] = 0.8 + 0.2 * swell
  }
  const slopeX = new Float32Array(n)
  const slopeY = new Float32Array(n)
  const edgeX = new Float32Array(n)
  const edgeY = new Float32Array(n)
  for (let y = 0; y < gh; y++) {
    for (let x = 0; x < gw; x++) {
      const i = y * gw + x
      const l = x > 0 ? i - 1 : i
      const r = x < gw - 1 ? i + 1 : i
      const u = y > 0 ? i - gw : i
      const d = y < gh - 1 ? i + gw : i
      slopeX[i] = (height[r] - height[l]) / (2 * cell)
      slopeY[i] = (height[d] - height[u]) / (2 * cell)
      edgeX[i] = (edge[r] - edge[l]) / (2 * cell)
      edgeY[i] = (edge[d] - edge[u]) / (2 * cell)
    }
  }

  // Where each pixel falls on the grid.
  const toGrid = (p: number, cells: number) =>
    Math.min(cells - 1.001, Math.max(0, (p + 0.5) / cell - 0.5))
  const colCell = new Int32Array(w)
  const colFrac = new Float32Array(w)
  for (let x = 0; x < w; x++) {
    const g = toGrid(x, gw)
    colCell[x] = Math.floor(g)
    colFrac[x] = g - colCell[x]
  }
  const rowCell = new Int32Array(h)
  const rowFrac = new Float32Array(h)
  for (let y = 0; y < h; y++) {
    const g = toGrid(y, gh)
    rowCell[y] = Math.floor(g)
    rowFrac[y] = g - rowCell[y]
  }

  // Light every pixel.
  const tex = felt(k)
  const T = tex.size
  const offsetX = Math.floor(Math.random() * T)
  const offsetY = Math.floor(Math.random() * T)
  const image = ctx.createImageData(w, h)
  const px = image.data
  // When side lit, only the light from the front is baked in (it looks the
  // same however the piece is turned); the smooth slopes are kept for the
  // side light.
  const slopes: Slopes | null = sideLit
    ? {
        x: new Float32Array(w * h),
        y: new Float32Array(w * h),
        coverage: new Float32Array(w * h),
      }
    : null
  const light = new Float32Array(w * h)
  const inside = new Uint8Array(w * h)
  const edges: Array<number> = []
  const [cr, cg, cb] = color
  for (let y = 0; y < h; y++) {
    const rowA = rowCell[y] * gw
    const fy = rowFrac[y]
    const texRow = ((y + offsetY) % T) * T
    for (let x = 0; x < w; x++) {
      const a = rowA + colCell[x]
      const fx = colFrac[x]
      const e = bilinear(edge, a, gw, fx, fy)
      if (e < 0.3) continue
      const ex = bilinear(edgeX, a, gw, fx, fy)
      const ey = bilinear(edgeY, a, gw, fx, fy)
      const steep = Math.sqrt(ex * ex + ey * ey) || 1e-6
      // Antialiased: the outline is where the edge field crosses one half.
      const alpha = clamp01((e - 0.5) / steep + 0.5)
      if (alpha === 0) continue
      const i = y * w + x
      const ti = texRow + ((x + offsetX) % T)
      const smoothX = bilinear(slopeX, a, gw, fx, fy)
      const smoothY = bilinear(slopeY, a, gw, fx, fy)
      const nx = -(smoothX + tex.dx[ti] * look.bump)
      const ny = -(smoothY + tex.dy[ti] * look.bump)
      const facingViewer = 1 / Math.sqrt(nx * nx + ny * ny + 1)
      const surface =
        bilinear(ambient, a, gw, fx, fy) * (0.86 + 0.4 * tex.height[ti])
      // Fibers on the turning edge catch a pale sheen.
      const rim = (1 - facingViewer) * (1 - facingViewer)
      const o = i * 4
      let value: number
      let sheen: number
      if (slopes) {
        value = (0.44 + 0.64 * facingViewer) * surface
        sheen = rim * 0.14
        const facingSmooth =
          1 / Math.sqrt(smoothX * smoothX + smoothY * smoothY + 1)
        slopes.x[i] = Math.max(
          -1,
          Math.min(1, -smoothX * facingSmooth * SIDE_GAIN)
        )
        slopes.y[i] = Math.max(
          -1,
          Math.min(1, -smoothY * facingSmooth * SIDE_GAIN)
        )
        slopes.coverage[i] = alpha
      } else {
        const facing = (nx * LIGHT.x + ny * LIGHT.y + LIGHT.z) * facingViewer
        // Wool scatters light, so it wraps softly past the terminator.
        const diffuse = Math.max(0, (facing + 0.25) / 1.25)
        value = (0.26 + 0.95 * diffuse) * surface
        sheen = rim * 0.2 * (0.35 + diffuse)
      }
      light[i] = value + sheen
      let r = cr
      let g = cg
      let b = cb
      if (value <= 1) {
        r *= value
        g *= value
        b *= value
      } else {
        const lift = (value - 1) * 0.5
        r += (255 - r) * lift
        g += (255 - g) * lift
        b += (255 - b) * lift
      }
      px[o] = r + (255 - r) * sheen
      px[o + 1] = g + (255 - g) * sheen
      px[o + 2] = b + (255 - b) * sheen
      px[o + 3] = alpha * 255
      if (alpha < 1) edges.push(i)
      else inside[i] = 1
    }
  }
  ctx.putImageData(image, 0, 0)
  if (edges.length === 0) return slopes

  // Loose fibers standing out all around the edge.
  const under = new Strands()
  const coat = new Strands()
  const tips = new Strands()
  const fuzzCount = Math.round(edges.length * look.fuzzDensity)
  for (let f = 0; f < fuzzCount; f++) {
    const i = edges[Math.floor(Math.random() * edges.length)]
    const x = i % w
    const y = (i - x) / w
    const a = rowCell[y] * gw + colCell[x]
    const gx = bilinear(edgeX, a, gw, colFrac[x], rowFrac[y])
    const gy = bilinear(edgeY, a, gw, colFrac[x], rowFrac[y])
    const steep = Math.hypot(gx, gy) || 1
    // Outward is down the edge field's slope.
    const ux = -gx / steep
    const uy = -gy / steep
    const depth = Math.random() ** 2 * look.fuzz * 0.9
    const rx = x - ux * depth
    const ry = y - uy * depth
    const shade = light[Math.round(ry) * w + Math.round(rx)] || light[i] || 0.7
    const stray = Math.random() < 0.03
    const reach =
      depth +
      look.fuzz *
        (stray ? 1.6 + Math.random() * 1.4 : 0.3 + Math.random() ** 2 * 1.1)
    const turn = (Math.random() - 0.5) * (stray ? 2.2 : 1.3)
    const dx = ux * Math.cos(turn) - uy * Math.sin(turn)
    const dy = ux * Math.sin(turn) + uy * Math.cos(turn)
    const curl = (Math.random() - 0.5) * (stray ? 1.2 : 0.7)
    const roll = Math.random()
    const strands = roll < 0.3 ? under : roll < 0.8 ? coat : tips
    strands.add(
      shade,
      { x: rx, y: ry },
      { x: rx + dx * reach, y: ry + dy * reach },
      curl
    )
  }

  // Fibers lying across the surface, darker and paler than the wool.
  const dark = new Strands()
  const pale = new Strands()
  const surfaceCount = Math.round(w * h * look.surface)
  for (let f = 0; f < surfaceCount; f++) {
    const x = Math.random() * w
    const y = Math.random() * h
    const i = Math.floor(y) * w + Math.floor(x)
    if (!inside[i]) continue
    const angle = Math.random() * Math.PI * 2
    const length = look.fuzz * (0.6 + Math.random() * 1.0)
    const strands = Math.random() < 0.5 ? dark : pale
    strands.add(
      light[i],
      { x, y },
      { x: x + Math.cos(angle) * length, y: y + Math.sin(angle) * length },
      (Math.random() - 0.5) * 0.9
    )
  }

  dark.stroke(ctx, color, 0.42 * k, 0.35, -0.2)
  pale.stroke(ctx, color, 0.38 * k, 0.4, 0.22)
  under.stroke(ctx, color, 0.6 * k, 0.25, 0)
  coat.stroke(ctx, color, 0.42 * k, 0.5, 0.18)
  tips.stroke(ctx, color, 0.32 * k, 0.55, 0.45)
  return slopes
}

/** Which way a piece's smooth surface faces, per pixel (for side light). */
interface Slopes {
  x: Float32Array
  y: Float32Array
  coverage: Float32Array
}

/**
 * The side light layers for a body, at half the screen's resolution (the
 * slopes are smooth): one per direction the light can come from.
 */
function sideLight(
  slopes: Slopes,
  w: number,
  h: number,
  color: Rgb,
  box: { x: number; y: number; width: number; height: number },
  k: number,
  pixelRatio: number
): SideLight {
  const stride = Math.max(1, Math.round(k / (pixelRatio * 0.5)))
  const x0 = Math.floor(box.x * k)
  const y0 = Math.floor(box.y * k)
  const lw = Math.ceil((box.width * k) / stride)
  const lh = Math.ceil((box.height * k) / stride)
  const [r, g, b] = color
  const pale = [
    r + (255 - r) * 0.65,
    g + (255 - g) * 0.65,
    b + (255 - b) * 0.65,
  ]
  const deep = [r * 0.38, g * 0.34, b * 0.42]
  // Where each layer pixel samples the sprite.
  const samples = new Int32Array(lw * lh).fill(-1)
  for (let ly = 0; ly < lh; ly++) {
    const sy = Math.min(h - 1, y0 + ly * stride + (stride >> 1))
    for (let lx = 0; lx < lw; lx++) {
      const sx = Math.min(w - 1, x0 + lx * stride + (stride >> 1))
      const i = sy * w + sx
      if (slopes.coverage[i] > 0) samples[ly * lw + lx] = i
    }
  }
  const layers: Array<HTMLCanvasElement> = []
  for (let step = 0; step < SIDE_STEPS; step++) {
    const angle = (step / SIDE_STEPS) * Math.PI * 2
    const cos = Math.cos(angle)
    const sin = Math.sin(angle)
    const canvas = newCanvas(lw, lh)
    layers.push(canvas)
    const ctx = context(canvas)
    if (!ctx) continue
    const image = ctx.createImageData(lw, lh)
    const data = image.data
    for (let p = 0; p < samples.length; p++) {
      const i = samples[p]
      if (i < 0) continue
      const v = slopes.x[i] * cos + slopes.y[i] * sin
      const tint = v > 0 ? pale : deep
      const o = p * 4
      data[o] = tint[0]
      data[o + 1] = tint[1]
      data[o + 2] = tint[2]
      data[o + 3] = Math.abs(v) * slopes.coverage[i] * 255
    }
    ctx.putImageData(image, 0, 0)
  }
  return { layers, ...box }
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
 * Renders a shape as a needle-felted wool toy: a rounded, bulging volume
 * with fine fibers over its whole surface, a fuzzy halo of loose fibers, a
 * soft glow, and a contact shadow. `size` is the toy's size in CSS px.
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
  const sprite = { originX: -minX, originY: -minY, width, height }

  const body = newCanvas(width * k, height * k)
  const path = new Path2D()
  for (const polygon of outline) {
    polygon.forEach((p, i) => {
      const x = (p.x - minX) * k
      const y = (p.y - minY) * k
      if (i === 0) path.moveTo(x, y)
      else path.lineTo(x, y)
    })
    path.closePath()
  }
  const s = size * k
  const slopes = feltPiece(
    body,
    path,
    rgb(color),
    k,
    {
      bevel: s * 0.12,
      dome: s * 0.38,
      bump: 2.2,
      fuzz: s * 0.022,
      fuzzDensity: 2.2,
      surface: 0.005,
    },
    true
  )
  // The light layers cover just the body (no room for fibers or shadow).
  const inset = pad - 2
  const box = {
    x: inset,
    y: inset,
    width: width - inset * 2,
    height: height - inset * 2,
  }
  const light = slopes
    ? sideLight(slopes, body.width, body.height, rgb(color), box, k, pixelRatio)
    : null

  // A soft fuzzy glow behind the fibers, then the toy over a contact
  // shadow. Both are soft, so they are added at screen size.
  const screen = toScreen(body, width, height, pixelRatio)
  release(body)
  const finished = newCanvas(screen.width, screen.height)
  const out = context(finished)
  if (!out) return { ...sprite, canvas: screen, light }
  out.save()
  out.shadowColor = "rgba(0, 0, 0, 0.4)"
  out.shadowBlur = 14 * pixelRatio
  out.shadowOffsetY = 6 * pixelRatio
  out.drawImage(screen, 0, 0)
  out.restore()
  out.save()
  out.globalAlpha = 0.3
  out.filter = `blur(${(size / 60) * pixelRatio}px)`
  out.globalCompositeOperation = "destination-over"
  out.drawImage(screen, 0, 0)
  out.restore()
  release(screen)

  return { ...sprite, canvas: finished, light }
}

/**
 * Draws a toy's sprite turned by `turn` (already applied to `ctx`), with
 * the side light added so it still comes from the top left of the screen.
 */
export function drawPlush(
  ctx: CanvasRenderingContext2D,
  sprite: Sprite,
  x: number,
  y: number,
  width: number,
  height: number,
  turn: number
) {
  ctx.drawImage(sprite.canvas, x, y, width, height)
  const { light } = sprite
  if (!light) return
  // The light's direction as seen by the turned toy.
  const cos = Math.cos(turn)
  const sin = Math.sin(turn)
  const lx = SIDE.x * cos + SIDE.y * sin
  const ly = -SIDE.x * sin + SIDE.y * cos
  const step =
    Math.round((Math.atan2(ly, lx) / (Math.PI * 2)) * SIDE_STEPS + SIDE_STEPS) %
    SIDE_STEPS
  const scaleX = width / sprite.width
  const scaleY = height / sprite.height
  const alpha = ctx.globalAlpha
  ctx.globalAlpha = alpha * SIDE_STRENGTH
  ctx.drawImage(
    light.layers[step],
    x + light.x * scaleX,
    y + light.y * scaleY,
    light.width * scaleX,
    light.height * scaleY
  )
  ctx.globalAlpha = alpha
}

/** The eyes' felt: a warm cream. */
const EYE_COLOR: Rgb = [252, 240, 214]

/**
 * Every eye is equally thick, as a share of the toys' base size; only its
 * length, angle and place change.
 */
export const EYE_THICKNESS = 0.1

/** Eye lengths come in steps of this many thicknesses. */
const EYE_STEP = 0.25
const EYE_LONGEST = 3.5

/** Eye sprites are drawn this thick, in sprite px. */
const EYE_PX = 48

/** An eye: a felted capsule drawn once and reused at any size. */
interface Eye {
  canvas: HTMLCanvasElement
  /** The capsule's own size on the canvas (the rest is shadow room). */
  capsuleWidth: number
  capsuleHeight: number
}

const eyes = new Map<number, Eye>()

/** An eye's length in thicknesses, rounded to a step (1 = round). */
function eyeLength(length: number) {
  return Math.min(
    EYE_LONGEST,
    Math.max(1, Math.round(length / EYE_STEP) * EYE_STEP)
  )
}

/** A capsule eye `length` thicknesses long (upright). */
function eye(length: number): Eye {
  const cached = eyes.get(length)
  if (cached) return cached
  const capsuleWidth = EYE_PX
  const capsuleHeight = EYE_PX * length
  const pad = 16
  const canvas = newCanvas(capsuleWidth + pad * 2, capsuleHeight + pad * 2)
  const result = { canvas, capsuleWidth, capsuleHeight }
  eyes.set(length, result)
  const shape = new Path2D()
  shape.roundRect(pad, pad, capsuleWidth, capsuleHeight, capsuleWidth / 2)
  const piece = newCanvas(canvas.width, canvas.height)
  feltPiece(piece, shape, EYE_COLOR, SUPERSAMPLE, {
    bevel: EYE_PX * 0.35,
    dome: EYE_PX * 0.25,
    bump: 0.7,
    fuzz: EYE_PX * 0.05,
    fuzzDensity: 0.8,
    surface: 0.0015,
  })
  const ctx = context(canvas)
  if (!ctx) return result
  // Sewn on: a soft shadow under the felt piece.
  ctx.shadowColor = "rgba(0, 0, 0, 0.38)"
  ctx.shadowBlur = 5
  ctx.shadowOffsetY = 3
  ctx.drawImage(piece, 0, 0)
  release(piece)
  return result
}

/** Draws every eye length up front, so a new face never stalls a frame. */
export function prepareEyes() {
  for (let length = 1; length <= EYE_LONGEST; length += EYE_STEP) eye(length)
}

/**
 * Draws an eye centered on (x, y): `thickness` thick and `length`
 * thicknesses long, turned by `angle` (0 = upright).
 */
function drawEye(
  ctx: CanvasRenderingContext2D,
  length: number,
  x: number,
  y: number,
  thickness: number,
  angle: number
) {
  const capsule = eye(eyeLength(length))
  const scale = thickness / capsule.capsuleWidth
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

/** The sixteen expressions; any toy can wear any of them. */
export const FACES = [
  "pills",
  "leanLeft",
  "leanRight",
  "dots",
  "ovals",
  "tall",
  "dashes",
  "shortDashes",
  "sleepy",
  "angry",
  "sad",
  "vee",
  "pillDot",
  "dotPill",
  "dotDash",
  "dashDot",
] as const

export type Face = (typeof FACES)[number]

/** The mascot keeps to its own few faces, so it is always recognizable. */
export const MASCOT_FACES: ReadonlyArray<Face> = [
  "pills",
  "dots",
  "pillDot",
  "leanRight",
]

const SIDEWAYS = Math.PI / 2

/**
 * Each face's two eyes: [length in thicknesses, x, y, angle], with x and y
 * as shares of the toy's size.
 */
const FACE_EYES: Record<
  Face,
  readonly [
    readonly [number, number, number, number],
    readonly [number, number, number, number],
  ]
> = {
  // Short, plump eyes like the reference: never long and thin.
  pills: [
    [2.25, -0.1, 0, 0],
    [2.25, 0.1, 0, 0],
  ],
  leanLeft: [
    [2.25, -0.1, 0, -0.3],
    [2.25, 0.1, 0, -0.3],
  ],
  leanRight: [
    [2.25, -0.1, 0, 0.3],
    [2.25, 0.1, 0, 0.3],
  ],
  dots: [
    [1, -0.11, 0, 0],
    [1, 0.11, 0, 0],
  ],
  ovals: [
    [1.5, -0.11, 0, 0],
    [1.5, 0.11, 0, 0],
  ],
  tall: [
    [2.75, -0.09, -0.02, 0],
    [2.75, 0.09, -0.02, 0],
  ],
  dashes: [
    [2, -0.11, 0.01, SIDEWAYS],
    [2, 0.11, 0.01, SIDEWAYS],
  ],
  shortDashes: [
    [1.5, -0.1, 0.02, SIDEWAYS],
    [1.5, 0.1, 0.02, SIDEWAYS],
  ],
  sleepy: [
    [2, -0.13, 0.05, SIDEWAYS],
    [2, 0.13, 0.05, SIDEWAYS],
  ],
  angry: [
    [1.75, -0.11, 0.02, SIDEWAYS + 0.35],
    [1.75, 0.11, 0.02, SIDEWAYS - 0.35],
  ],
  sad: [
    [1.75, -0.11, 0.02, SIDEWAYS - 0.35],
    [1.75, 0.11, 0.02, SIDEWAYS + 0.35],
  ],
  vee: [
    [2, -0.11, 0, -0.35],
    [2, 0.11, 0, 0.35],
  ],
  pillDot: [
    [2.25, -0.1, 0, 0],
    [1, 0.1, 0.02, 0],
  ],
  dotPill: [
    [1, -0.1, 0.02, 0],
    [2.25, 0.1, 0, 0],
  ],
  dotDash: [
    [1, -0.1, 0, 0],
    [1.75, 0.1, 0.01, SIDEWAYS],
  ],
  dashDot: [
    [1.75, -0.1, 0.01, SIDEWAYS],
    [1, 0.1, 0, 0],
  ],
}

/**
 * Where a toy wears its face, so no two look alike: shifted aside, up or
 * down, eyes closer or wider apart, and longer or shorter (never thicker).
 */
export interface FacePlace {
  /** Shift across and down, as shares of the toy's size. */
  x: number
  y: number
  /** How far apart the eyes are (1 = as designed). */
  spread: number
  /** How long the eyes are (1 = as designed). */
  length: number
}

export const CENTERED: FacePlace = { x: 0, y: 0, spread: 1, length: 1 }

/** A random place for a face. */
export function randomFacePlace(): FacePlace {
  return {
    x: (Math.random() - 0.5) * 0.1,
    y: -0.07 + Math.random() * 0.12,
    spread: 0.85 + Math.random() * 0.35,
    length: 0.85 + Math.random() * 0.3,
  }
}

/**
 * Draws a face centered on the current origin: `size` is the toy's size,
 * `thickness` every eye's thickness (in the same units). Closed eyes (a
 * blink) are short sideways capsules.
 */
export function drawFace(
  ctx: CanvasRenderingContext2D,
  face: Face,
  size: number,
  thickness: number,
  closed: boolean,
  place: FacePlace = CENTERED
) {
  const s = size
  const pair = FACE_EYES[face].map(([length, x, y, angle]) =>
    closed
      ? {
          length: eyeLength(1.75 * place.length),
          x,
          y: y + 0.02,
          angle: SIDEWAYS,
        }
      : { length: eyeLength(length * place.length), x, y, angle }
  )
  // How far an eye reaches sideways from its center.
  const reach = (one: (typeof pair)[number]) =>
    thickness / 2 +
    ((one.length - 1) * thickness * Math.abs(Math.sin(one.angle))) / 2
  // Eyes drawn closer or longer never touch: keep a gap between them.
  let leftX = pair[0].x * place.spread * s
  let rightX = pair[1].x * place.spread * s
  const gap = rightX - leftX - reach(pair[0]) - reach(pair[1])
  const minGap = thickness * 0.9
  if (gap < minGap) {
    leftX -= (minGap - gap) / 2
    rightX += (minGap - gap) / 2
  }
  for (const [one, x] of [
    [pair[0], leftX],
    [pair[1], rightX],
  ] as const) {
    drawEye(
      ctx,
      one.length,
      x + place.x * s,
      (one.y + place.y) * s,
      thickness,
      one.angle
    )
  }
}
