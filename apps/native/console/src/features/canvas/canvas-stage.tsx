import { useId, useRef } from "react"
import type { KeyboardEvent, PointerEvent } from "react"
import { useQuery } from "@tanstack/react-query"
import { cn } from "@workspace/ui/lib/utils"

import { BAND_HEIGHT_MM, BAND_WIDTH_MM, cmykToCss, nudge } from "./element"
import type { CanvasElement } from "./element"
import { shapeQuery } from "./queries"
import { WristbandPreview } from "@/features/artwork/wristband-preview"
import type { SecurityCutDto } from "@/lib/ipc/bindings"
import { useT } from "@/lib/i18n"

/** Drag positions snap to this step (mm). */
const DRAG_STEP_MM = 0.1

interface Drag {
  id: string
  pointerX: number
  pointerY: number
  xMm: number
  yMm: number
  /** Millimetres per CSS pixel. */
  scale: number
}

interface CanvasStageProps {
  wristbandId: string
  name: string
  /** Changes whenever the artwork or the wristband's settings change. */
  revision: string
  securityCut: SecurityCutDto
  elements: Array<CanvasElement>
  /** Each element's value for the current row; `null` when its column is missing. */
  /** Per element; null: its column is missing; undefined: loading. */
  values: Array<string | null | undefined>
  selectedId: string | null
  onSelect: (id: string | null) => void
  /** Applies `change` to the latest version of element `id`. */
  onUpdate: (
    id: string,
    change: (element: CanvasElement) => CanvasElement
  ) => void
  onDelete: (id: string) => void
  readOnly: boolean
}

/**
 * The wristband at true proportions: the engine's render of the artwork,
 * with the elements drawn on top from the engine's outlines. Drag or use
 * the arrow keys to move the selected element (Shift: 1 mm steps).
 */
export function CanvasStage({
  wristbandId,
  name,
  revision,
  securityCut,
  elements,
  values,
  selectedId,
  onSelect,
  onUpdate,
  onDelete,
  readOnly,
}: CanvasStageProps) {
  const clipId = useId()
  const t = useT()
  const svg = useRef<SVGSVGElement>(null)
  const drag = useRef<Drag | null>(null)
  const selected = elements.find((el) => el.id === selectedId) ?? null

  const startDrag = (event: PointerEvent, el: CanvasElement) => {
    event.stopPropagation()
    onSelect(el.id)
    const box = svg.current?.getBoundingClientRect()
    if (readOnly || !box || event.button !== 0) return
    try {
      svg.current?.setPointerCapture(event.pointerId)
    } catch {
      // The pointer is already gone; the drag simply ends on pointer up.
    }
    drag.current = {
      id: el.id,
      pointerX: event.clientX,
      pointerY: event.clientY,
      xMm: el.xMm,
      yMm: el.yMm,
      scale: BAND_WIDTH_MM / box.width,
    }
  }

  const moveDrag = (event: PointerEvent) => {
    const d = drag.current
    if (!d) return
    const snap = (v: number) => Math.round(v / DRAG_STEP_MM) * DRAG_STEP_MM
    const x = snap(d.xMm + (event.clientX - d.pointerX) * d.scale)
    const y = snap(d.yMm + (event.clientY - d.pointerY) * d.scale)
    onUpdate(d.id, (el) =>
      x === el.xMm && y === el.yMm ? el : nudge(el, x - el.xMm, y - el.yMm)
    )
  }

  const endDrag = (event: PointerEvent) => {
    if (svg.current?.hasPointerCapture(event.pointerId)) {
      svg.current.releasePointerCapture(event.pointerId)
    }
    drag.current = null
  }

  const onKeyDown = (event: KeyboardEvent) => {
    if (!selected || readOnly) return
    const step = event.shiftKey ? 1 : 0.1
    const moves: Record<string, [number, number]> = {
      ArrowLeft: [-step, 0],
      ArrowRight: [step, 0],
      ArrowUp: [0, -step],
      ArrowDown: [0, step],
    }
    const move = moves[event.key] as [number, number] | undefined
    if (move) {
      event.preventDefault()
      onUpdate(selected.id, (el) => nudge(el, move[0], move[1]))
    } else if (event.key === "Delete" || event.key === "Backspace") {
      event.preventDefault()
      onDelete(selected.id)
    }
  }

  return (
    <div
      role="application"
      aria-label={t("canvas.canvas")}
      tabIndex={0}
      onKeyDown={onKeyDown}
      className="relative rounded-sm outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-4 focus-visible:ring-offset-background"
    >
      <WristbandPreview
        wristbandId={wristbandId}
        name={name}
        revision={revision}
        securityCut={securityCut}
      />
      <svg
        ref={svg}
        viewBox={`0 0 ${BAND_WIDTH_MM} ${BAND_HEIGHT_MM}`}
        className="absolute inset-0 h-full w-full touch-none select-none"
        onPointerDown={() => onSelect(null)}
        onPointerMove={moveDrag}
        onPointerUp={endDrag}
        onPointerCancel={endDrag}
      >
        <defs>
          <clipPath id={clipId}>
            <rect width={BAND_WIDTH_MM} height={BAND_HEIGHT_MM} />
          </clipPath>
        </defs>
        <g clipPath={`url(#${clipId})`}>
          {elements.map((el, i) => (
            <CanvasItem
              key={el.id}
              element={el}
              value={values[i]}
              readOnly={readOnly}
              onPointerDown={(event) => startDrag(event, el)}
            />
          ))}
        </g>
        {selected && <SelectionBox element={selected} />}
      </svg>
    </div>
  )
}

/** Translates to the box and turns it about its centre (counter-clockwise). */
const frame = (el: CanvasElement) =>
  `translate(${el.xMm} ${el.yMm}) rotate(${-el.rotationDeg} ${el.widthMm / 2} ${el.heightMm / 2})`

function CanvasItem({
  element: el,
  value,
  readOnly,
  onPointerDown,
}: {
  element: CanvasElement
  value: string | null | undefined
  readOnly: boolean
  onPointerDown: (event: PointerEvent) => void
}) {
  const shape = useQuery({
    ...shapeQuery(el, value ?? ""),
    enabled: typeof value === "string",
  })
  const missing = value === null
  const t = useT()
  return (
    <g
      transform={frame(el)}
      onPointerDown={onPointerDown}
      data-element={el.id}
      className={cn(!readOnly && "cursor-move")}
    >
      {el.panel && (
        <rect
          x={el.panel.offsetXMm}
          y={el.panel.offsetYMm}
          width={el.panel.widthMm}
          height={el.panel.heightMm}
          fill="#ffffff"
        />
      )}
      {!missing && shape.data?.path && (
        <path d={shape.data.path} fill={cmykToCss(el.color)} />
      )}
      {/* The whole box takes clicks, not only the ink. */}
      <rect width={el.widthMm} height={el.heightMm} fill="transparent" />
      {missing && (
        <>
          <rect
            width={el.widthMm}
            height={el.heightMm}
            fill="none"
            className="stroke-destructive"
            strokeWidth={1}
            strokeDasharray="3 2"
            vectorEffect="non-scaling-stroke"
          />
          <text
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

function SelectionBox({ element: el }: { element: CanvasElement }) {
  return (
    <g transform={frame(el)} pointerEvents="none" data-slot="selection">
      {/* A halo under the dashes keeps the box visible on any artwork. */}
      <rect
        width={el.widthMm}
        height={el.heightMm}
        fill="none"
        className="stroke-background"
        strokeWidth={3}
        vectorEffect="non-scaling-stroke"
      />
      <rect
        width={el.widthMm}
        height={el.heightMm}
        fill="none"
        className="stroke-foreground"
        strokeWidth={1.5}
        strokeDasharray="4 3"
        vectorEffect="non-scaling-stroke"
      />
    </g>
  )
}
