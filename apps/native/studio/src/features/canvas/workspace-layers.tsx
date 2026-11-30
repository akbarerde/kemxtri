import { useQuery } from "@tanstack/react-query"
import { cn } from "@workspace/ui/lib/utils"

import { BAND_HEIGHT_MM, BAND_WIDTH_MM, cmykToCss } from "./element"
import type { CanvasElement } from "./element"
import { elementInkBox, framePoint, rectPoints, toWorld } from "./geometry"
import type { Frame, Point } from "./geometry"
import type { Handle } from "./ops"
import { shapeQuery } from "./queries"
import { toScreen } from "./viewport"
import type { View } from "./viewport"
import { useT } from "@/lib/i18n"

/** The workspace's drawing: elements, outlines, handles, guides, grid. */

const HANDLE_PX = 8
/** A handle takes presses a little beyond its square. */
const HANDLE_HIT_PX = 12

const ROTATE_CURSOR = `url("data:image/svg+xml,${encodeURIComponent(
  '<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke-linecap="round" stroke-linejoin="round"><g stroke="white" stroke-width="4"><path d="M5 13a7 7 0 1 0 2-5"/><path d="M4 4v5h5"/></g><g stroke="black" stroke-width="2"><path d="M5 13a7 7 0 1 0 2-5"/><path d="M4 4v5h5"/></g></svg>'
)}") 12 12, crosshair`

const RESIZE_CURSORS = ["ew-resize", "nwse-resize", "ns-resize", "nesw-resize"]
/** The resize cursor along the screen direction `v`. */
function resizeCursor(v: Point) {
  const deg = ((Math.atan2(v.y, v.x) * 180) / Math.PI + 180) % 180
  return RESIZE_CURSORS[Math.round(deg / 45) % 4] ?? "move"
}

/** The element's box corners on the wristband. */
export const boxPoints = (el: CanvasElement) =>
  rectPoints(elementInkBox(el)).map((p) => toWorld(el, p))

/** Translates to the box and turns it about its centre (counter-clockwise). */
const placeFrame = (el: CanvasElement) =>
  `translate(${el.xMm} ${el.yMm}) rotate(${-el.rotationDeg} ${el.widthMm / 2} ${el.heightMm / 2})`

export function CanvasItem({
  element: el,
  value,
  interactive,
  readOnly,
}: {
  element: CanvasElement
  value: string | null | undefined
  interactive: boolean
  readOnly: boolean
}) {
  const shape = useQuery({
    ...shapeQuery(el, value ?? ""),
    enabled: typeof value === "string",
  })
  const missing = value === null
  const contentPanel =
    el.kind.kind === "text" && el.kind.fit === "content"
      ? shape.data?.contentPanelMm
      : null
  const t = useT()
  return (
    <g
      transform={placeFrame(el)}
      data-element={interactive ? el.id : undefined}
      className={cn(interactive && !readOnly && "cursor-move")}
    >
      {el.panel && !el.panel.hidden && (
        <rect
          x={contentPanel?.[0] ?? el.panel.offsetXMm}
          y={contentPanel?.[1] ?? el.panel.offsetYMm}
          width={contentPanel?.[2] ?? el.panel.widthMm}
          height={contentPanel?.[3] ?? el.panel.heightMm}
          fill={cmykToCss(el.panel.color)}
        />
      )}
      {!missing && shape.data?.path && (
        <path d={shape.data.path} fill={cmykToCss(el.color)} />
      )}
      {/* The whole box takes clicks, not only the ink. */}
      {interactive && <rect {...elementInkBox(el)} fill="transparent" />}
      {missing && (
        <>
          <rect
            data-color-warning
            width={el.widthMm}
            height={el.heightMm}
            fill="none"
            className="stroke-destructive"
            strokeWidth={1}
            strokeDasharray="3 2"
            vectorEffect="non-scaling-stroke"
          />
          <text
            data-color-warning
            x={el.widthMm / 2}
            y={el.heightMm / 2}
            textAnchor="middle"
            dominantBaseline="central"
            fontSize={1.8}
            className="fill-destructive font-sans"
          >
            {t("canvas.missingColumn")}
          </text>
        </>
      )}
    </g>
  )
}

export function Outline({
  points,
  dashed,
}: {
  points: Array<Point>
  dashed: boolean
}) {
  const d = points.map((p) => `${p.x},${p.y}`).join(" ")
  return (
    <polygon
      points={d}
      fill="none"
      className="stroke-sky-500"
      strokeWidth={1}
      strokeDasharray={dashed ? "3 3" : undefined}
      pointerEvents="none"
    />
  )
}

const CORNERS: Array<Handle> = [
  { u: 0, v: 0 },
  { u: 1, v: 0 },
  { u: 1, v: 1 },
  { u: 0, v: 1 },
]
const SIDES: Array<Handle> = [
  { u: 0.5, v: 0 },
  { u: 1, v: 0.5 },
  { u: 0.5, v: 1 },
  { u: 0, v: 0.5 },
]

/** CorelDRAW's handles: squares to scale, curved arrows to rotate. */
export function SelectionHandles({
  frame,
  view,
  mode,
  readOnly,
  sides,
}: {
  frame: Frame
  view: View
  mode: "scale" | "rotate"
  readOnly: boolean
  /** Side handles too (not for a text whose box follows its text). */
  sides: boolean
}) {
  const at = (h: Handle) => toScreen(view, framePoint(frame, h.u, h.v))
  const center = toScreen(view, frame.center)
  const corners = CORNERS.map(at)
  return (
    <g>
      <Outline points={corners} dashed={false} />
      {!readOnly &&
        mode === "scale" &&
        [...CORNERS, ...(sides ? SIDES : [])].map((h) => {
          const p = at(h)
          return (
            <g
              key={`${h.u}-${h.v}`}
              data-handle={`scale:${h.u}:${h.v}`}
              style={{
                cursor: resizeCursor({ x: p.x - center.x, y: p.y - center.y }),
              }}
            >
              <rect
                x={p.x - HANDLE_HIT_PX / 2}
                y={p.y - HANDLE_HIT_PX / 2}
                width={HANDLE_HIT_PX}
                height={HANDLE_HIT_PX}
                fill="transparent"
              />
              <rect
                x={p.x - HANDLE_PX / 2}
                y={p.y - HANDLE_PX / 2}
                width={HANDLE_PX}
                height={HANDLE_PX}
                className="fill-neutral-950 stroke-white"
                strokeWidth={1}
              />
            </g>
          )
        })}
      {!readOnly &&
        mode === "rotate" &&
        CORNERS.map((h) => {
          const p = at(h)
          const out = Math.atan2(p.y - center.y, p.x - center.x)
          const deg = (out * 180) / Math.PI + 45
          return (
            <g
              key={`${h.u}-${h.v}`}
              data-handle={`rotate:${h.u}:${h.v}`}
              transform={`translate(${p.x} ${p.y}) rotate(${deg})`}
              style={{ cursor: ROTATE_CURSOR }}
            >
              <circle r={9} fill="transparent" />
              <RotateGlyph />
            </g>
          )
        })}
      {mode === "scale" || readOnly ? (
        <g pointerEvents="none" className="stroke-neutral-950" strokeWidth={1}>
          <path
            d={`M${center.x - 4} ${center.y - 4}L${center.x + 4} ${center.y + 4}M${center.x + 4} ${center.y - 4}L${center.x - 4} ${center.y + 4}`}
            className="stroke-white"
            strokeWidth={3}
          />
          <path
            d={`M${center.x - 4} ${center.y - 4}L${center.x + 4} ${center.y + 4}M${center.x + 4} ${center.y - 4}L${center.x - 4} ${center.y + 4}`}
          />
        </g>
      ) : (
        <g pointerEvents="none" fill="none">
          <circle
            cx={center.x}
            cy={center.y}
            r={5}
            className="stroke-white"
            strokeWidth={3}
          />
          <circle
            cx={center.x}
            cy={center.y}
            r={5}
            className="stroke-neutral-950"
            strokeWidth={1}
          />
          <circle
            cx={center.x}
            cy={center.y}
            r={1.5}
            className="fill-neutral-950"
          />
        </g>
      )}
    </g>
  )
}

/**
 * CorelDRAW's curved double arrow at a top-right corner (bulging up and
 * right, away from the frame); turned for the other corners.
 */
const ROTATE_GLYPH = (() => {
  const rad = Math.PI / 180
  const c = { x: -4, y: 4 }
  const r = 9
  const at = (deg: number) => ({
    x: c.x + r * Math.cos(deg * rad),
    y: c.y + r * Math.sin(deg * rad),
  })
  const n = (v: number) => v.toFixed(2)
  // An arrowhead at `p`, pointing along the arc's travel (`way` ±1).
  const head = (deg: number, way: number) => {
    const p = at(deg)
    const tx = -Math.sin(deg * rad) * way
    const ty = Math.cos(deg * rad) * way
    const back = { x: p.x - 3 * tx, y: p.y - 3 * ty }
    return `M${n(back.x + 2.2 * ty)} ${n(back.y - 2.2 * tx)}L${n(p.x)} ${n(p.y)}L${n(back.x - 2.2 * ty)} ${n(back.y + 2.2 * tx)}`
  }
  const from = at(-100)
  const to = at(10)
  return `M${n(from.x)} ${n(from.y)}A${r} ${r} 0 0 1 ${n(to.x)} ${n(to.y)}${head(10, 1)}${head(-100, -1)}`
})()

function RotateGlyph() {
  return (
    <g fill="none" strokeLinecap="round" strokeLinejoin="round">
      <path d={ROTATE_GLYPH} className="stroke-white" strokeWidth={4} />
      <path d={ROTATE_GLYPH} className="stroke-neutral-950" strokeWidth={1.5} />
    </g>
  )
}

export function GuideLine({
  axis,
  at,
  index,
  view,
  width,
  height,
}: {
  axis: "x" | "y"
  at: number
  index: number | null
  view: View
  width: number
  height: number
}) {
  const s = toScreen(view, { x: at, y: at })
  const vertical = axis === "x"
  const common = {
    "data-guide": index === null ? undefined : `${axis}:${index}`,
    style: { cursor: vertical ? "col-resize" : "row-resize" },
  }
  return vertical ? (
    <g {...common}>
      <line
        x1={s.x}
        x2={s.x}
        y1={0}
        y2={height}
        stroke="transparent"
        strokeWidth={7}
      />
      <line
        x1={s.x}
        x2={s.x}
        y1={0}
        y2={height}
        className="stroke-sky-500"
        strokeWidth={1}
      />
    </g>
  ) : (
    <g {...common}>
      <line
        y1={s.y}
        y2={s.y}
        x1={0}
        x2={width}
        stroke="transparent"
        strokeWidth={7}
      />
      <line
        y1={s.y}
        y2={s.y}
        x1={0}
        x2={width}
        className="stroke-sky-500"
        strokeWidth={1}
      />
    </g>
  )
}

/** Keep the grid on the artwork and coarsen it when zoomed out. */
export function GridLines({ zoom, stepMm }: { zoom: number; stepMm: number }) {
  let step = stepMm
  while (step * zoom < 6) step *= 5
  const parts: Array<string> = []
  for (let x = step; x < BAND_WIDTH_MM; x += step) {
    parts.push(`M${x} 0V${BAND_HEIGHT_MM}`)
  }
  for (let y = step; y < BAND_HEIGHT_MM; y += step) {
    parts.push(`M0 ${y}H${BAND_WIDTH_MM}`)
  }
  return (
    <path
      d={parts.join("")}
      fill="none"
      className="stroke-sky-500/30"
      strokeWidth={1}
      vectorEffect="non-scaling-stroke"
      pointerEvents="none"
    />
  )
}
