/**
 * Edits on a whole layout: groups, stacking order, copies, alignment and
 * the mouse transforms (move, scale, rotate). Each returns the elements
 * unchanged (the same array) when nothing changes.
 *
 * Pure module with relative imports only, so scratch checks can load it.
 */
import {
  LIMITS,
  PANEL_INSET_MM,
  clampElement,
  hasPaddedPanel,
  paddedPanel,
} from "./element"
import type { CanvasElement } from "./element"
import { fitText } from "./fit"
import type { TextMetrics } from "./fit"
import {
  centerOf,
  elementBounds,
  elementFrame,
  frameOf,
  framePoint,
  turn,
  unionOf,
  withCenter,
} from "./geometry"
import type { Frame, Point, Rect } from "./geometry"
import { snapCoord } from "./snap"
import type { SnapLine, SnapTargets } from "./snap"

/** Rounds away float noise (1e-4). */
const tidy = (v: number) => Math.round(v * 10000) / 10000

const unchangedOr = (
  before: Array<CanvasElement>,
  after: Array<CanvasElement>
) =>
  after.length === before.length && after.every((el, i) => el === before[i])
    ? before
    : after

/** The element's unit: its group's members, or itself. */
export function unitOf(
  elements: ReadonlyArray<CanvasElement>,
  id: string
): Array<string> {
  const el = elements.find((e) => e.id === id)
  if (!el) return []
  if (el.group === null) return [el.id]
  return elements.filter((e) => e.group === el.group).map((e) => e.id)
}

/** `ids` plus every member of the groups they touch, in stacking order. */
export function withGroups(
  elements: ReadonlyArray<CanvasElement>,
  ids: ReadonlyArray<string>
): Array<string> {
  const chosen = new Set(ids)
  const groups = new Set(
    elements.filter((e) => chosen.has(e.id)).map((e) => e.group)
  )
  return elements
    .filter(
      (e) => chosen.has(e.id) || (e.group !== null && groups.has(e.group))
    )
    .map((e) => e.id)
}

/** `ids` split into what moves as one: the chosen members of each group. */
export function unitsOf(
  elements: ReadonlyArray<CanvasElement>,
  ids: ReadonlyArray<string>
): Array<Array<string>> {
  const units: Array<Array<string>> = []
  const byGroup = new Map<string, Array<string>>()
  for (const el of elements) {
    if (!ids.includes(el.id)) continue
    if (el.group === null) {
      units.push([el.id])
      continue
    }
    const unit = byGroup.get(el.group)
    if (unit) {
      unit.push(el.id)
    } else {
      const fresh = [el.id]
      byGroup.set(el.group, fresh)
      units.push(fresh)
    }
  }
  return units
}

/** Bounds of the elements `ids`. */
export function boundsOfIds(
  elements: ReadonlyArray<CanvasElement>,
  ids: ReadonlyArray<string>
): Rect | null {
  return unionOf(elements.filter((e) => ids.includes(e.id)).map(elementBounds))
}

/**
 * Keeps each group together in the stacking order (at its first member)
 * and dissolves a group of one.
 */
export function normalize(
  elements: Array<CanvasElement>
): Array<CanvasElement> {
  const counts = new Map<string, number>()
  for (const el of elements) {
    if (el.group !== null) {
      counts.set(el.group, (counts.get(el.group) ?? 0) + 1)
    }
  }
  const out: Array<CanvasElement> = []
  const placed = new Set<string>()
  for (const el of elements) {
    const group = el.group
    if (group === null) {
      out.push(el)
    } else if ((counts.get(group) ?? 0) < 2) {
      out.push({ ...el, group: null })
    } else if (!placed.has(group)) {
      placed.add(group)
      out.push(...elements.filter((m) => m.group === group))
    }
  }
  return unchangedOr(elements, out)
}

/** Groups `ids` (with their groups) where the topmost of them is. */
export function groupIds(
  elements: Array<CanvasElement>,
  ids: ReadonlyArray<string>,
  groupId: string
): Array<CanvasElement> {
  const members = new Set(withGroups(elements, ids))
  if (members.size < 2) return elements
  let top = -1
  elements.forEach((e, i) => {
    if (members.has(e.id)) top = i
  })
  const below = elements.slice(0, top + 1).filter((e) => !members.has(e.id))
  const grouped = elements
    .filter((e) => members.has(e.id))
    .map((e) => ({ ...e, group: groupId }))
  return normalize([...below, ...grouped, ...elements.slice(top + 1)])
}

/** Dissolves every group `ids` touch. */
export function ungroupIds(
  elements: Array<CanvasElement>,
  ids: ReadonlyArray<string>
): Array<CanvasElement> {
  const groups = new Set(
    elements
      .filter((e) => ids.includes(e.id) && e.group !== null)
      .map((e) => e.group)
  )
  if (groups.size === 0) return elements
  return elements.map((e) =>
    e.group !== null && groups.has(e.group) ? { ...e, group: null } : e
  )
}

export function removeIds(
  elements: Array<CanvasElement>,
  ids: ReadonlyArray<string>
): Array<CanvasElement> {
  return unchangedOr(
    elements,
    normalize(elements.filter((e) => !ids.includes(e.id)))
  )
}

/** Moves `ids` by `dx`, `dy` mm. */
export function moveIds(
  elements: Array<CanvasElement>,
  ids: ReadonlyArray<string>,
  dx: number,
  dy: number
): Array<CanvasElement> {
  if (dx === 0 && dy === 0) return elements
  return elements.map((e) =>
    ids.includes(e.id)
      ? clampElement({ ...e, xMm: tidy(e.xMm + dx), yMm: tidy(e.yMm + dy) })
      : e
  )
}

export type OrderMove = "front" | "forward" | "backward" | "back"

/** Restacks the units `ids` touch (whole groups). */
export function reorder(
  elements: Array<CanvasElement>,
  ids: ReadonlyArray<string>,
  how: OrderMove
): Array<CanvasElement> {
  const chosen = new Set(withGroups(elements, ids))
  const units: Array<Array<CanvasElement>> = []
  for (const el of elements) {
    const last = units.at(-1)
    if (last && el.group !== null && last[0].group === el.group) {
      last.push(el)
    } else {
      units.push([el])
    }
  }
  const picked = (unit: Array<CanvasElement>) => chosen.has(unit[0].id)
  let next = [...units]
  const swap = (i: number, j: number) => {
    const a = next[i]
    next[i] = next[j]
    next[j] = a
  }
  if (how === "front") {
    next = [...units.filter((u) => !picked(u)), ...units.filter(picked)]
  } else if (how === "back") {
    next = [...units.filter(picked), ...units.filter((u) => !picked(u))]
  } else if (how === "forward") {
    for (let i = next.length - 2; i >= 0; i -= 1) {
      if (picked(next[i]) && !picked(next[i + 1])) swap(i, i + 1)
    }
  } else {
    for (let i = 1; i < next.length; i += 1) {
      if (picked(next[i]) && !picked(next[i - 1])) swap(i, i - 1)
    }
  }
  return unchangedOr(elements, next.flat())
}

/** Copies with new ids, moved by `dx`, `dy`; copied groups get new ids. */
export function cloneAll(
  source: ReadonlyArray<CanvasElement>,
  newId: () => string,
  dx = 0,
  dy = 0
): Array<CanvasElement> {
  const groups = new Map<string, string>()
  const groupFor = (group: string) => {
    const known = groups.get(group)
    if (known) return known
    const fresh = newId()
    groups.set(group, fresh)
    return fresh
  }
  return source.map((e) =>
    clampElement({
      ...e,
      id: newId(),
      group: e.group === null ? null : groupFor(e.group),
      xMm: tidy(e.xMm + dx),
      yMm: tidy(e.yMm + dy),
    })
  )
}

export type AlignEdge =
  "left" | "centerX" | "right" | "top" | "centerY" | "bottom"

/** Aligns each unit of `ids` to `target` (a group moves as one). */
export function alignIds(
  elements: Array<CanvasElement>,
  ids: ReadonlyArray<string>,
  edge: AlignEdge,
  target: Rect
): Array<CanvasElement> {
  let next = elements
  for (const unit of unitsOf(elements, ids)) {
    const b = boundsOfIds(elements, unit)
    if (!b) continue
    let dx = 0
    let dy = 0
    if (edge === "left") dx = target.x - b.x
    if (edge === "right") dx = target.x + target.width - (b.x + b.width)
    if (edge === "centerX") {
      dx = target.x + target.width / 2 - (b.x + b.width / 2)
    }
    if (edge === "top") dy = target.y - b.y
    if (edge === "bottom") dy = target.y + target.height - (b.y + b.height)
    if (edge === "centerY") {
      dy = target.y + target.height / 2 - (b.y + b.height / 2)
    }
    next = moveIds(next, unit, tidy(dx), tidy(dy))
  }
  return next
}

/**
 * Spreads the units of `ids` with equal gaps along `axis`; the first and
 * last stay. Needs three units.
 */
export function distributeIds(
  elements: Array<CanvasElement>,
  ids: ReadonlyArray<string>,
  axis: "x" | "y"
): Array<CanvasElement> {
  const units = unitsOf(elements, ids).flatMap((unit) => {
    const b = boundsOfIds(elements, unit)
    if (!b) return []
    return [
      axis === "x"
        ? { unit, start: b.x, size: b.width }
        : { unit, start: b.y, size: b.height },
    ]
  })
  if (units.length < 3) return elements
  units.sort((a, b) => a.start - b.start)
  const head = units[0]
  const tail = units[units.length - 1]
  const span = tail.start + tail.size - head.start
  const used = units.reduce((sum, u) => sum + u.size, 0)
  const gap = (span - used) / (units.length - 1)
  let next = elements
  let at = head.start
  for (const u of units) {
    const shift = tidy(at - u.start)
    next =
      axis === "x"
        ? moveIds(next, u.unit, shift, 0)
        : moveIds(next, u.unit, 0, shift)
    at += u.size + gap
  }
  return next
}

/** A handle of the frame: (u, v) 0, 0.5 or 1 across and down. */
export interface Handle {
  u: number
  v: number
}

const scalePanel = (
  el: CanvasElement,
  next: CanvasElement,
  sx: number,
  sy: number,
  lockRatio = false
) => {
  if (!el.panel) return null
  if (!lockRatio && hasPaddedPanel(el)) {
    return paddedPanel(next.widthMm, next.heightMm, el.panel)
  }
  return {
    ...el.panel,
    offsetXMm: tidy(el.panel.offsetXMm * sx),
    offsetYMm: tidy(el.panel.offsetYMm * sy),
    widthMm: tidy(el.panel.widthMm * sx),
    heightMm: tidy(el.panel.heightMm * sy),
  }
}

const MIN_FACTOR = 0.01

function panelScaleLimit(el: CanvasElement, metrics?: TextMetrics) {
  const panel = el.panel
  if (el.kind.kind !== "text" || !panel || panel.hidden) return MIN_FACTOR
  const inset = 2 * PANEL_INSET_MM
  const [minSize] = LIMITS.sizePt
  const minWidth = !metrics
    ? LIMITS.width[0]
    : Math.min(
        LIMITS.width[1],
        Math.max(LIMITS.width[0], metrics.inkWidthPerPtMm * minSize)
      )
  const minHeight = !metrics
    ? LIMITS.height[0]
    : Math.min(
        LIMITS.height[1],
        Math.max(LIMITS.height[0], metrics.inkHeightPerPtMm * minSize)
      )
  return Math.max(
    (minWidth + inset) / panel.widthMm,
    (minHeight + inset) / panel.heightMm
  )
}

/**
 * Scales the elements `ids` of `start` by dragging `handle` of `frame` to
 * `pointer`. Corners keep proportions; `fromCenter` holds the centre
 * instead of the opposite handle. Text fits inside the resized panel.
 * Unpanelled text scales its point size at the corners. A QR stays square.
 * With several elements, side handles stretch only upright text boxes.
 */
export function scaleIds(
  start: Array<CanvasElement>,
  ids: ReadonlyArray<string>,
  frame: Frame,
  handle: Handle,
  pointer: Point,
  fromCenter: boolean,
  lockRatio: boolean,
  metricsFor?: (el: CanvasElement) => TextMetrics | undefined
): Array<CanvasElement> {
  const w = frame.width
  const h = frame.height
  const rel = turn(
    { x: pointer.x - frame.center.x, y: pointer.y - frame.center.y },
    -frame.rotationDeg
  )
  const au = fromCenter ? 0.5 : 1 - handle.u
  const av = fromCenter ? 0.5 : 1 - handle.v
  const ax = (au - 0.5) * w
  const ay = (av - 0.5) * h
  const hx = (handle.u - 0.5) * w
  const hy = (handle.v - 0.5) * h
  let sx = handle.u === 0.5 || hx === ax ? 1 : (rel.x - ax) / (hx - ax)
  let sy = handle.v === 0.5 || hy === ay ? 1 : (rel.y - ay) / (hy - ay)
  sx = Math.max(sx, MIN_FACTOR)
  sy = Math.max(sy, MIN_FACTOR)
  const corner = handle.u !== 0.5 && handle.v !== 0.5
  const chosen = start.filter((e) => ids.includes(e.id))
  const single = chosen.length === 1 ? chosen[0] : undefined
  const proportional = corner || lockRatio
  const scale = () =>
    handle.u === 0.5 ? sy : handle.v === 0.5 ? sx : Math.max(sx, sy)
  if (lockRatio) {
    const requested = scale()
    if (Math.abs(requested - 1) < 1e-8) return start
    let min = MIN_FACTOR
    let max = Infinity
    for (const el of chosen) {
      min = Math.max(min, panelScaleLimit(el, metricsFor?.(el)))
      if (el.panel && !el.panel.hidden) {
        max = Math.min(
          max,
          LIMITS.panelWidth[1] / el.panel.widthMm,
          LIMITS.panelHeight[1] / el.panel.heightMm
        )
      }
      if (el.kind.kind === "qr") {
        min = Math.max(min, LIMITS.qr[0] / el.widthMm)
        max = Math.min(max, LIMITS.qr[1] / el.widthMm)
      } else if (!el.panel || el.panel.hidden) {
        min = Math.max(
          min,
          LIMITS.width[0] / el.widthMm,
          LIMITS.height[0] / el.heightMm
        )
        max = Math.min(
          max,
          LIMITS.width[1] / el.widthMm,
          LIMITS.height[1] / el.heightMm
        )
      }
    }
    if (min > max) return start
    sx = sy = Math.min(max, Math.max(min, requested))
  }

  if (single) {
    if (Math.abs(sx - 1) < 1e-8 && Math.abs(sy - 1) < 1e-8) return start
    const qr = single.kind.kind === "qr"
    const padded =
      single.panel && !single.panel.hidden && hasPaddedPanel(single)
    if (padded && !lockRatio) {
      // The visible frame includes padding that stays fixed during the drag.
      sx = Math.max(1 + ((sx - 1) * w) / single.widthMm, MIN_FACTOR)
      sy = Math.max(1 + ((sy - 1) * h) / single.heightMm, MIN_FACTOR)
    }
    if (proportional || qr) {
      const s = scale()
      sx = s
      sy = s
    }
    let next = clampElement({
      ...single,
      widthMm: tidy(single.widthMm * sx),
      heightMm: tidy(single.heightMm * sy),
      kind:
        single.kind.kind === "text" && proportional
          ? {
              ...single.kind,
              sizePt: Math.round(single.kind.sizePt * sx * 100) / 100,
            }
          : single.kind,
    })
    const fx = next.widthMm / single.widthMm
    const fy = next.heightMm / single.heightMm
    next = clampElement({
      ...next,
      panel:
        lockRatio && !qr
          ? scalePanel(single, next, sx, sy, true)
          : scalePanel(single, next, fx, fy),
    })
    const metrics = metricsFor?.(single)
    if (next.panel && !next.panel.hidden) {
      next = fitText(next, metrics, {
        fillPanel: lockRatio || !proportional || !padded,
      })
    }
    // The anchor stays where it was on the wristband.
    const anchor = framePoint(frame, au, av)
    const resizedAnchor = framePoint(elementFrame(next), au, av)
    const done = clampElement({
      ...next,
      xMm: tidy(next.xMm + anchor.x - resizedAnchor.x),
      yMm: tidy(next.yMm + anchor.y - resizedAnchor.y),
    })
    return start.map((e) => (e.id === single.id ? done : e))
  }

  if (corner && !lockRatio) {
    const s = Math.max(sx, sy)
    sx = s
    sy = s
  }
  const anchor = framePoint(frame, au, av)
  return start.map((e) => {
    if (!ids.includes(e.id)) return e
    const c = centerOf(e)
    const center = {
      x: anchor.x + (c.x - anchor.x) * sx,
      y: anchor.y + (c.y - anchor.y) * sy,
    }
    let sized = e
    if (proportional) {
      sized = clampElement({
        ...e,
        widthMm: tidy(e.widthMm * sx),
        heightMm: tidy(e.heightMm * sy),
        kind:
          e.kind.kind === "text"
            ? { ...e.kind, sizePt: Math.round(e.kind.sizePt * sx * 100) / 100 }
            : e.kind,
      })
      const f = sized.widthMm / e.widthMm
      sized = {
        ...sized,
        panel:
          lockRatio && e.kind.kind === "text"
            ? scalePanel(e, sized, sx, sy, true)
            : scalePanel(e, sized, f, f),
      }
    } else if (e.kind.kind === "text") {
      const quarter = Math.round(e.rotationDeg / 90)
      if (Math.abs(e.rotationDeg - quarter * 90) < 0.01) {
        const across = quarter % 2 === 0
        const fx = across ? sx : sy
        const fy = across ? sy : sx
        sized = clampElement({
          ...e,
          widthMm: tidy(e.widthMm * fx),
          heightMm: tidy(e.heightMm * fy),
        })
        sized = {
          ...sized,
          panel: scalePanel(
            e,
            sized,
            sized.widthMm / e.widthMm,
            sized.heightMm / e.heightMm
          ),
        }
      }
    }
    const placed = withCenter(sized, center)
    const positioned = clampElement({
      ...placed,
      xMm: tidy(placed.xMm),
      yMm: tidy(placed.yMm),
    })
    const metrics = metricsFor?.(e)
    return sized !== e && positioned.panel && !positioned.panel.hidden
      ? fitText(positioned, metrics, {
          fillPanel: lockRatio || !proportional || !hasPaddedPanel(e),
        })
      : positioned
  })
}

/** Snap the rendered handle along its resize path, including rotated frames. */
export function snapResize(
  start: Array<CanvasElement>,
  ids: ReadonlyArray<string>,
  frame: Frame,
  handle: Handle,
  pointer: Point,
  fromCenter: boolean,
  lockRatio: boolean,
  targets: SnapTargets,
  tolerance: number,
  metricsFor?: (el: CanvasElement) => TextMetrics | undefined
): { elements: Array<CanvasElement>; lines: Array<SnapLine> } {
  const resize = (p: Point) =>
    scaleIds(start, ids, frame, handle, p, fromCenter, lockRatio, metricsFor)
  const handleAt = (elements: Array<CanvasElement>) =>
    framePoint(frameOf(elements, ids) ?? frame, handle.u, handle.v)
  let elements = resize(pointer)
  const actual = handleAt(elements)
  const only =
    ids.length === 1 ? start.find((el) => el.id === ids[0]) : undefined
  const padded =
    !lockRatio && only?.panel && !only.panel.hidden && hasPaddedPanel(only)
      ? only
      : undefined
  const direction = turn(
    {
      x: (handle.u - 0.5) * (padded?.widthMm ?? frame.width),
      y: (handle.v - 0.5) * (padded?.heightMm ?? frame.height),
    },
    frame.rotationDeg
  )
  const length = Math.hypot(direction.x, direction.y)
  if (length === 0) return { elements, lines: [] }
  const unit = { x: direction.x / length, y: direction.y / length }
  let nearest = Infinity
  let lines: Array<SnapLine> = []
  for (const axis of ["x", "y"] as const) {
    if (Math.abs(unit[axis]) < 1e-6) continue
    const snap = snapCoord(actual[axis], axis, targets, tolerance)
    if (!snap.line) continue
    const distance = (snap.value - actual[axis]) / unit[axis]
    if (Math.abs(distance) > tolerance || Math.abs(distance) >= nearest)
      continue
    const candidate = resize({
      x: actual.x + unit.x * distance,
      y: actual.y + unit.y * distance,
    })
    if (Math.abs(handleAt(candidate)[axis] - snap.value) > 0.001) continue
    elements = candidate
    lines = [snap.line]
    nearest = Math.abs(distance)
  }
  return { elements, lines }
}

/** Turns the elements `ids` of `start` by `deg` (counter-clockwise) about `center`. */
export function rotateIds(
  start: Array<CanvasElement>,
  ids: ReadonlyArray<string>,
  center: Point,
  deg: number
): Array<CanvasElement> {
  if (deg === 0) return start
  return start.map((e) => {
    if (!ids.includes(e.id)) return e
    const c = centerOf(e)
    const v = turn({ x: c.x - center.x, y: c.y - center.y }, deg)
    const placed = withCenter(
      { ...e, rotationDeg: e.rotationDeg + deg },
      { x: center.x + v.x, y: center.y + v.y }
    )
    return clampElement({
      ...placed,
      xMm: tidy(placed.xMm),
      yMm: tidy(placed.yMm),
    })
  })
}
