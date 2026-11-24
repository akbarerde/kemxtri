/**
 * The launch screen's physics (matter-js): plush toys fall from above at
 * random, land nearly upright and pile up until they fill the window, then
 * fade away one by one.
 */
import Matter from "matter-js"

import {
  SHAPE_COLORS,
  SHAPE_FACES,
  SHAPE_WEIGHTS,
  drawFace,
  drawPlush,
  makePlushSprite,
} from "./plush"
import type { Face, Outline, ShapeKind, Sprite } from "./plush"

const { Bodies, Body, Composite, Engine, Events } = Matter

interface Toy {
  body: Matter.Body
  kind: ShapeKind
  sprite: Sprite
  /** Size relative to the sprite's. */
  scale: number
  /** The body's angle when the sprite was drawn (upright). */
  baseAngle: number
  face: Face
  /** Where the face sits below the center, as a share of the size. */
  faceDrop: number
  nextBlink: number
  blinkUntil: number
  nextFace: number
  /** Squash along `squashAxis` (0 = at rest), and how fast it changes. */
  squash: number
  squashSpeed: number
  squashAxis: number
  /** Offset of the slow "breathing" swell, so toys don't swell in step. */
  breath: number
  /** When this toy starts fading out, after the pile starts leaving. */
  leaveDelay: number
  /** How the toy is turned in depth: foreshortening and where it looks. */
  yaw: number
  pitch: number
}

/** The squash spring: stiffness and damping per frame (at 60 fps). */
const SPRING = { stiffness: 0.45, damping: 0.85 }
const SQUASH_LIMIT = { min: -0.03, max: 0.09 }
/** Sprites are drawn for the biggest toy, so none is ever upscaled. */
const SPRITE_SCALE = 1.35
/** Toy sizes vary this much around the base size. */
const SIZE_RANGE = { min: 0.75, max: 1.35 }
/** Each toy's fade when the pile leaves, and the spread of their starts. */
const LEAVE = { fadeMs: 380, spreadMs: 260 }

const BODY = {
  friction: 0.4,
  frictionStatic: 0.7,
  restitution: 0.18,
  frictionAir: 0.006,
  density: 0.0015,
  // Toys may sink into each other a little: soft contacts, not hard ones.
  slop: 0.12,
}

/** A body for `kind`, `size` px across, centered on (x, y). */
function createBody(kind: ShapeKind, size: number, x: number, y: number) {
  const s = size
  switch (kind) {
    case "ball":
      return Bodies.circle(x, y, s * 0.48, BODY)
    case "square":
      return Bodies.rectangle(x, y, s * 0.88, s * 0.88, {
        ...BODY,
        chamfer: { radius: s * 0.26 },
      })
    case "hexagon": {
      const hexagon = Bodies.polygon(x, y, 6, s * 0.52, {
        ...BODY,
        chamfer: { radius: s * 0.1 },
      })
      // A flat top and bottom, like the reference.
      Body.rotate(hexagon, Math.PI / 6)
      return hexagon
    }
    case "triangle": {
      const triangle = Bodies.polygon(x, y, 3, s * 0.62, {
        ...BODY,
        chamfer: { radius: s * 0.16 },
      })
      // matter-js points one corner left; turn it to point up.
      Body.rotate(triangle, Math.PI / 2)
      return triangle
    }
    case "pill":
      return Bodies.rectangle(x, y, s * 1.05, s * 0.62, {
        ...BODY,
        chamfer: { radius: s * 0.3 },
      })
    case "x": {
      const arm = () =>
        Bodies.rectangle(x, y, s * 1.02, s * 0.38, {
          chamfer: { radius: s * 0.19 },
        })
      const a = arm()
      const b = arm()
      Body.rotate(a, Math.PI / 4)
      Body.rotate(b, -Math.PI / 4)
      return Body.create({ ...BODY, parts: [a, b] })
    }
  }
}

/** The body's outline around its center, as drawn at its current angle. */
function outlineOf(body: Matter.Body): Outline {
  const parts = body.parts.length > 1 ? body.parts.slice(1) : [body]
  return parts.map((part) =>
    part.vertices.map((v) => ({
      x: v.x - body.position.x,
      y: v.y - body.position.y,
    }))
  )
}

function pick<T>(items: ReadonlyArray<T>): T {
  return items[Math.floor(Math.random() * items.length)]
}

function pickKind(): ShapeKind {
  let roll = Math.random()
  for (const [kind, weight] of SHAPE_WEIGHTS) {
    roll -= weight
    if (roll <= 0) return kind
  }
  return "x"
}

export interface PlushPileOptions {
  canvas: HTMLCanvasElement
  width: number
  height: number
  pixelRatio: number
  /** How long the toys keep falling, in ms. */
  spawnMs: number
  /** Called when a falling toy first lands; `impact` is 0–1. */
  onLand?: (impact: number, size: number) => void
}

/** A running pile of plush toys drawn on `canvas`. */
export class PlushPile {
  private readonly engine = Engine.create({
    gravity: { x: 0, y: 1 },
    enableSleeping: false,
  })
  private readonly toys = new Map<number, Toy>()
  private readonly sprites = new Map<string, Sprite>()
  private readonly ctx: CanvasRenderingContext2D | null
  private readonly size: number
  private readonly total: number
  /** When each toy drops, in ms: irregular, in loose waves. */
  private readonly schedule: Array<number>
  private spawned = 0
  private elapsed = 0
  private frame = 0
  private last = 0
  private stopped = false
  private leftAt: number | null = null

  constructor(private readonly options: PlushPileOptions) {
    const { canvas, width, height, pixelRatio } = options
    canvas.width = Math.round(width * pixelRatio)
    canvas.height = Math.round(height * pixelRatio)
    this.ctx = canvas.getContext("2d")

    // Big toys: about a quarter of the window's height.
    this.size = Math.max(120, Math.min(300, Math.min(width, height) / 4.2))
    // Enough to fill the window to the top.
    this.total = Math.ceil((width * height) / (this.size * this.size * 1.05))
    // Random gaps (some short, some long) so toys drop in loose waves.
    const gaps = Array.from(
      { length: this.total },
      () => -Math.log(1 - Math.random() * 0.98) * (0.6 + Math.random())
    )
    const sum = gaps.reduce((total, gap) => total + gap, 0)
    // The first toy drops right away.
    let at = 0
    this.schedule = gaps.map((gap) => {
      const when = at
      at += (gap / sum) * options.spawnMs
      return when
    })

    const thick = 200
    Composite.add(this.engine.world, [
      Bodies.rectangle(width / 2, height + thick / 2, width * 3, thick, {
        isStatic: true,
      }),
      Bodies.rectangle(-thick / 2, 0, thick, height * 4, { isStatic: true }),
      Bodies.rectangle(width + thick / 2, 0, thick, height * 4, {
        isStatic: true,
      }),
    ])

    Events.on(this.engine, "collisionStart", (event) => {
      for (const pair of event.pairs) {
        const a = pair.bodyA.parent
        const b = pair.bodyB.parent
        const { normal } = pair.collision
        // How hard they meet, along the contact normal.
        const impact = Math.abs(
          (a.velocity.x - b.velocity.x) * normal.x +
            (a.velocity.y - b.velocity.y) * normal.y
        )
        for (const body of [a, b]) {
          const toy = this.toys.get(body.id)
          if (!toy) continue
          // A firm plush: a slight squash along the normal that settles
          // back without wobbling.
          toy.squashSpeed += Math.min(impact, 22) * 0.004
          toy.squashAxis = Math.atan2(normal.y, normal.x)
          if (!toy.body.plugin.landed) {
            toy.body.plugin.landed = true
            if (impact > 1.5) {
              this.options.onLand?.(
                Math.min(1, impact / 18),
                this.size * toy.scale
              )
            }
          }
        }
      }
    })

    // Every sprite up front, so drawing one never stalls the animation.
    for (const [kind] of SHAPE_WEIGHTS) {
      for (const color of SHAPE_COLORS[kind]) this.spriteFor(kind, color)
    }
  }

  start() {
    this.last = performance.now()
    const tick = (now: number) => {
      if (this.stopped) return
      const dt = Math.min(now - this.last, 1000 / 30)
      this.last = now
      this.step(dt, now)
      this.draw(now)
      this.frame = requestAnimationFrame(tick)
    }
    this.frame = requestAnimationFrame(tick)
  }

  /** Fades the toys out one by one, each swelling and drifting outwards. */
  leave() {
    this.leftAt = performance.now()
    this.spawned = this.total
  }

  /** How long `leave` takes until the last toy is gone. */
  static get leaveMs() {
    return LEAVE.fadeMs + LEAVE.spreadMs
  }

  stop() {
    this.stopped = true
    cancelAnimationFrame(this.frame)
    Events.off(this.engine, "collisionStart")
    Engine.clear(this.engine)
  }

  private step(dt: number, now: number) {
    const { width, spawnMs } = this.options
    this.elapsed += dt
    while (
      this.spawned < this.total &&
      this.schedule[this.spawned] <= Math.min(this.elapsed, spawnMs)
    ) {
      this.spawn(Math.random() * width, now)
      this.spawned++
    }
    Engine.update(this.engine, dt)
    const frames = dt / (1000 / 60)
    for (const toy of this.toys.values()) {
      const force =
        -SPRING.stiffness * toy.squash - SPRING.damping * toy.squashSpeed
      toy.squashSpeed += force * frames
      toy.squash = Math.max(
        SQUASH_LIMIT.min,
        Math.min(SQUASH_LIMIT.max, toy.squash + toy.squashSpeed * frames)
      )
    }
  }

  private spawn(x: number, now: number) {
    const kind = pickKind()
    const color = pick(SHAPE_COLORS[kind])
    const scale =
      SIZE_RANGE.min + Math.random() * (SIZE_RANGE.max - SIZE_RANGE.min)
    const size = this.size
    const y = -size * scale * (0.6 + Math.random() * 0.9)
    const left = size * scale * 0.55
    const body = createBody(
      kind,
      size * scale,
      Math.max(left, Math.min(this.options.width - left, x)),
      y
    )
    const sprite = this.spriteFor(kind, color)
    const baseAngle = body.angle
    // Every toy tumbles in differently.
    Body.setAngle(body, baseAngle + (Math.random() - 0.5) * 2.2)
    Body.setVelocity(body, {
      x: (Math.random() - 0.5) * 7,
      y: 2 + Math.random() * 4,
    })
    Body.setAngularVelocity(body, (Math.random() - 0.5) * 0.22)
    body.plugin = { landed: false }
    this.toys.set(body.id, {
      body,
      kind,
      sprite,
      scale,
      baseAngle,
      face: pick(SHAPE_FACES[kind]),
      faceDrop: kind === "triangle" ? 0.12 : 0,
      nextBlink: now + 900 + Math.random() * 2500,
      blinkUntil: 0,
      nextFace: now + 1500 + Math.random() * 3000,
      squash: 0,
      squashSpeed: 0,
      squashAxis: Math.PI / 2,
      breath: Math.random() * Math.PI * 2,
      leaveDelay: Math.random() * LEAVE.spreadMs,
      yaw: (Math.random() - 0.5) * 1.2,
      pitch: (Math.random() - 0.5) * 0.9,
    })
    Composite.add(this.engine.world, body)
  }

  /**
   * The sprite for a shape and color, drawn once at the base size from the
   * body's own outline, so the fur follows exactly what collides.
   */
  private spriteFor(kind: ShapeKind, color: string): Sprite {
    const key = `${kind}:${color}`
    let sprite = this.sprites.get(key)
    if (!sprite) {
      const size = this.size * SPRITE_SCALE
      sprite = makePlushSprite(
        outlineOf(createBody(kind, size, 0, 0)),
        color,
        this.options.pixelRatio,
        size
      )
      this.sprites.set(key, sprite)
    }
    return sprite
  }

  private draw(now: number) {
    const { ctx } = this
    if (!ctx) return
    const { width, height, pixelRatio } = this.options
    ctx.setTransform(pixelRatio, 0, 0, pixelRatio, 0, 0)
    ctx.clearRect(0, 0, width, height)
    ctx.imageSmoothingQuality = "high"
    for (const toy of this.toys.values()) {
      const { body, sprite, scale } = toy
      const { x, y } = body.position
      if (y < -this.size * 3 || y > height + this.size * 3) continue

      // Leaving: fade, swell and drift away from the middle.
      let fade = 0
      if (this.leftAt !== null) {
        fade = Math.min(
          1,
          Math.max(0, (now - this.leftAt - toy.leaveDelay) / LEAVE.fadeMs)
        )
        if (fade >= 1) continue
      }
      const eased = fade * fade
      const dx = x - width / 2
      const dy = y - height / 2
      const distance = Math.hypot(dx, dy) || 1
      const drift = eased * this.size * 0.35

      if (now > toy.nextBlink) {
        toy.blinkUntil = now + 130
        toy.nextBlink = now + 1600 + Math.random() * 3200
      }
      if (now > toy.nextFace) {
        toy.face = pick(SHAPE_FACES[toy.kind])
        toy.nextFace = now + 1800 + Math.random() * 3500
      }

      ctx.save()
      ctx.globalAlpha = 1 - fade
      ctx.translate(x + (dx / distance) * drift, y + (dy / distance) * drift)
      // Soft body: squash along the last impact, keeping its volume, plus
      // a slow swell so the pile looks alive, and the swell when leaving.
      const swell =
        (1 + 0.014 * Math.sin(now / 650 + toy.breath)) * (1 + eased * 0.25)
      ctx.rotate(toy.squashAxis)
      ctx.scale((1 - toy.squash) * swell, (1 + toy.squash * 0.7) * swell)
      ctx.rotate(-toy.squashAxis)
      ctx.rotate(body.angle - toy.baseAngle)
      // Turned in depth: the body narrows the way it faces, and its face
      // shifts towards that side.
      ctx.scale(
        1 - Math.abs(Math.sin(toy.yaw)) * 0.32,
        1 - Math.abs(Math.sin(toy.pitch)) * 0.26
      )
      const drawScale = scale / SPRITE_SCALE
      drawPlush(
        ctx,
        sprite,
        -sprite.originX * drawScale,
        -sprite.originY * drawScale,
        sprite.width * drawScale,
        sprite.height * drawScale,
        body.angle - toy.baseAngle
      )
      const s = this.size * scale
      ctx.translate(
        Math.sin(toy.yaw) * s * 0.17,
        Math.sin(toy.pitch) * s * 0.14 + s * toy.faceDrop
      )
      drawFace(
        ctx,
        toy.face,
        this.size * scale * (toy.kind === "x" ? 0.82 : 1),
        now < toy.blinkUntil
      )
      ctx.restore()
    }
  }
}

/** The mascot alone, still, in the middle (for reduced motion). */
export function drawStillMascot(
  canvas: HTMLCanvasElement,
  width: number,
  height: number,
  pixelRatio: number
) {
  canvas.width = Math.round(width * pixelRatio)
  canvas.height = Math.round(height * pixelRatio)
  const ctx = canvas.getContext("2d")
  if (!ctx) return
  const size = Math.max(120, Math.min(260, Math.min(width, height) / 4))
  const sprite = makePlushSprite(
    outlineOf(createBody("x", size, 0, 0)),
    SHAPE_COLORS.x[0],
    pixelRatio,
    size
  )
  ctx.setTransform(pixelRatio, 0, 0, pixelRatio, 0, 0)
  ctx.imageSmoothingQuality = "high"
  ctx.translate(width / 2, height / 2)
  drawPlush(
    ctx,
    sprite,
    -sprite.originX,
    -sprite.originY,
    sprite.width,
    sprite.height,
    0
  )
  drawFace(ctx, "pills", size * 0.82, false)
}
