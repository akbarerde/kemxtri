/**
 * The launch screen's physics (matter-js): plush toys fall from above at
 * random, pile up inside the window, and are flung out at the end.
 */
import Matter from "matter-js"

import {
  FACES,
  SHAPE_COLORS,
  SHAPE_WEIGHTS,
  drawFace,
  makePlushSprite,
} from "./plush"
import type { Face, Outline, ShapeKind, Sprite } from "./plush"

const { Bodies, Body, Composite, Engine, Events, Sleeping } = Matter

interface Toy {
  body: Matter.Body
  kind: ShapeKind
  sprite: Sprite
  /** Size relative to the sprite's. */
  scale: number
  /** The body's angle when the sprite was drawn. */
  baseAngle: number
  face: Face
  /** Where the face sits below the center, as a share of the size. */
  faceDrop: number
  nextBlink: number
  blinkUntil: number
  /** Squash along `squashAxis` (0 = at rest), and how fast it changes. */
  squash: number
  squashSpeed: number
  squashAxis: number
  /** Offset of the slow "breathing" swell, so toys don't swell in step. */
  breath: number
}

/** The squash spring: stiffness and damping per frame (at 60 fps). */
const SPRING = { stiffness: 0.3, damping: 0.2 }
const SQUASH_LIMIT = { min: -0.14, max: 0.24 }

const BODY = {
  friction: 0.45,
  frictionStatic: 0.8,
  restitution: 0.15,
  frictionAir: 0.012,
  density: 0.0015,
  // Toys may sink into each other a little: soft contacts, not hard ones.
  slop: 0.35,
}

/** A body for `kind`, `size` px across, centered on (x, y). */
function createBody(kind: ShapeKind, size: number, x: number, y: number) {
  const s = size
  switch (kind) {
    case "ball":
      return Bodies.circle(x, y, s * 0.48, BODY)
    case "cloud":
      // Three puffs over a rounded base.
      return Body.create({
        ...BODY,
        parts: [
          Bodies.circle(x - s * 0.26, y + s * 0.06, s * 0.24),
          Bodies.circle(x, y - s * 0.1, s * 0.3),
          Bodies.circle(x + s * 0.26, y + s * 0.05, s * 0.23),
          Bodies.rectangle(x, y + s * 0.14, s * 0.62, s * 0.3, {
            chamfer: { radius: s * 0.12 },
          }),
        ],
      })
    case "square":
      return Bodies.rectangle(x, y, s * 0.86, s * 0.86, {
        ...BODY,
        chamfer: { radius: s * 0.2 },
      })
    case "hexagon":
      return Bodies.polygon(x, y, 6, s * 0.5, {
        ...BODY,
        chamfer: { radius: s * 0.1 },
      })
    case "triangle": {
      const triangle = Bodies.polygon(x, y, 3, s * 0.6, {
        ...BODY,
        chamfer: { radius: s * 0.14 },
      })
      // matter-js points one corner left; turn it to point up.
      Body.rotate(triangle, Math.PI / 2)
      return triangle
    }
    case "pill":
      return Bodies.rectangle(x, y, s * 1.1, s * 0.58, {
        ...BODY,
        chamfer: { radius: s * 0.29 },
      })
    case "x": {
      const arm = () =>
        Bodies.rectangle(x, y, s * 1.02, s * 0.36, {
          chamfer: { radius: s * 0.18 },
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
    gravity: { x: 0, y: 1.25 },
    enableSleeping: true,
  })
  private readonly walls: Array<Matter.Body>
  private readonly toys = new Map<number, Toy>()
  private readonly sprites = new Map<string, Sprite>()
  private readonly ctx: CanvasRenderingContext2D | null
  private readonly size: number
  private readonly total: number
  private spawned = 0
  private elapsed = 0
  private frame = 0
  private last = 0
  private stopped = false

  constructor(private readonly options: PlushPileOptions) {
    const { canvas, width, height, pixelRatio } = options
    canvas.width = Math.round(width * pixelRatio)
    canvas.height = Math.round(height * pixelRatio)
    this.ctx = canvas.getContext("2d")

    // Big, like toys in a box: about a fifth of the window's height.
    this.size = Math.max(96, Math.min(230, Math.min(width, height) / 5.2))
    // Enough to fill the window to the top.
    this.total = Math.ceil((width * height) / (this.size * this.size * 0.8))

    const thick = 200
    this.walls = [
      Bodies.rectangle(width / 2, height + thick / 2, width * 3, thick, {
        isStatic: true,
      }),
      Bodies.rectangle(-thick / 2, 0, thick, height * 4, { isStatic: true }),
      Bodies.rectangle(width + thick / 2, 0, thick, height * 4, {
        isStatic: true,
      }),
    ]
    Composite.add(this.engine.world, this.walls)

    // Every sprite up front, so drawing one never stalls the animation.
    for (const [kind] of SHAPE_WEIGHTS) {
      for (const color of SHAPE_COLORS[kind]) this.spriteFor(kind, color)
    }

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
          // Squash along the normal; the spring makes it wobble back.
          toy.squashSpeed += Math.min(impact, 22) * 0.011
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

  /** Flings every toy out of the window, away from the center. */
  burst() {
    const { width, height } = this.options
    Composite.remove(this.engine.world, this.walls)
    for (const toy of this.toys.values()) {
      const { body } = toy
      Sleeping.set(body, false)
      const dx = body.position.x - width / 2
      const dy = body.position.y - height / 2
      const distance = Math.hypot(dx, dy) || 1
      const speed = 14 + Math.random() * 10
      Body.setVelocity(body, {
        x: (dx / distance) * speed,
        y: (dy / distance) * speed - 6,
      })
      Body.setAngularVelocity(body, (Math.random() - 0.5) * 0.4)
    }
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
    const due = Math.min(
      this.total,
      Math.floor((this.elapsed / spawnMs) * this.total)
    )
    while (this.spawned < due) {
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
    const scale = 0.88 + Math.random() * 0.24
    const size = this.size
    const y = -size * (0.8 + Math.random() * 1.5)
    const left = size * 0.6
    const body = createBody(
      kind,
      size * scale,
      Math.max(left, Math.min(this.options.width - left, x)),
      y
    )
    const sprite = this.spriteFor(kind, color)
    const baseAngle = body.angle
    Body.setAngle(body, baseAngle + (Math.random() - 0.5) * 1.2)
    Body.setVelocity(body, {
      x: (Math.random() - 0.5) * 3,
      y: 2 + Math.random() * 3,
    })
    Body.setAngularVelocity(body, (Math.random() - 0.5) * 0.12)
    body.plugin = { landed: false }
    this.toys.set(body.id, {
      body,
      kind,
      sprite,
      scale,
      baseAngle,
      face: kind === "x" ? "bars" : pick(FACES),
      faceDrop: kind === "triangle" ? 0.1 : kind === "cloud" ? 0.04 : 0,
      nextBlink: now + 1200 + Math.random() * 3000,
      blinkUntil: 0,
      squash: 0,
      squashSpeed: 0,
      squashAxis: Math.PI / 2,
      breath: Math.random() * Math.PI * 2,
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
      sprite = makePlushSprite(
        outlineOf(createBody(kind, this.size, 0, 0)),
        color,
        this.options.pixelRatio,
        this.size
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
      if (now > toy.nextBlink) {
        toy.blinkUntil = now + 130
        toy.nextBlink = now + 1500 + Math.random() * 3500
      }
      ctx.save()
      ctx.translate(x, y)
      // Soft body: squash along the last impact, keeping its volume, plus
      // a slow swell so the pile looks alive.
      const swell = 1 + 0.014 * Math.sin(now / 650 + toy.breath)
      ctx.rotate(toy.squashAxis)
      ctx.scale((1 - toy.squash) * swell, (1 + toy.squash * 0.7) * swell)
      ctx.rotate(-toy.squashAxis)
      ctx.rotate(body.angle - toy.baseAngle)
      ctx.drawImage(
        sprite.canvas,
        -sprite.originX * scale,
        -sprite.originY * scale,
        sprite.width * scale,
        sprite.height * scale
      )
      // The face stays upright relative to the toy as drawn.
      ctx.translate(0, this.size * scale * toy.faceDrop)
      drawFace(
        ctx,
        toy.face,
        this.size * scale * (toy.kind === "x" ? 0.8 : 1),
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
  ctx.drawImage(
    sprite.canvas,
    -sprite.originX,
    -sprite.originY,
    sprite.width,
    sprite.height
  )
  drawFace(ctx, "bars", size * 0.8, false)
}
