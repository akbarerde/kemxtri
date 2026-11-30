import type { ReactNode } from "react"

import { useT } from "@/lib/i18n"

export const RULER_PX = 20
const RULER_STEPS = [0.1, 0.2, 0.5, 1, 2, 5, 10, 20, 50, 100, 200, 500]

/** Millimetres along the top or left edge, the origin at the wristband. */
export function Ruler({
  side,
  length,
  offset,
  zoom,
  marker,
}: {
  side: "top" | "left"
  length: number
  offset: number
  zoom: number
  marker: number | null
}) {
  const t = useT()
  const major = RULER_STEPS.find((s) => s * zoom >= 60) ?? 500
  const lead = Number(String(major).replace(/[0.]/g, "").charAt(0))
  const minor = major / (lead === 2 ? 4 : 5)
  const from = Math.floor(-offset / zoom / minor) * minor
  const to = (length - offset) / zoom
  const ticks: Array<ReactNode> = []
  const horizontal = side === "top"
  for (let mm = from; mm <= to; mm += minor) {
    const value = Math.round(mm * 1000) / 1000
    const pos = value * zoom + offset
    const isMajor = Math.abs(value / major - Math.round(value / major)) < 1e-6
    const size = isMajor ? RULER_PX : RULER_PX / 3
    ticks.push(
      horizontal ? (
        <line
          key={value}
          x1={pos}
          x2={pos}
          y1={RULER_PX - size}
          y2={RULER_PX}
          className="stroke-muted-foreground/60"
          strokeWidth={1}
        />
      ) : (
        <line
          key={value}
          y1={pos}
          y2={pos}
          x1={RULER_PX - size}
          x2={RULER_PX}
          className="stroke-muted-foreground/60"
          strokeWidth={1}
        />
      )
    )
    if (isMajor) {
      const label = t.number(value, { maximumFractionDigits: 1 })
      ticks.push(
        horizontal ? (
          <text
            key={`l${value}`}
            x={pos + 3}
            y={9}
            className="fill-muted-foreground text-[9px]"
          >
            {label}
          </text>
        ) : (
          <text
            key={`l${value}`}
            transform={`translate(9 ${pos + 3}) rotate(-90)`}
            textAnchor="end"
            className="fill-muted-foreground text-[9px]"
          >
            {label}
          </text>
        )
      )
    }
  }
  const markerPos = marker === null ? null : marker * zoom + offset
  return (
    <svg
      width={horizontal ? length : RULER_PX}
      height={horizontal ? RULER_PX : length}
      className="block"
    >
      {ticks}
      {markerPos !== null &&
        (horizontal ? (
          <line
            x1={markerPos}
            x2={markerPos}
            y1={0}
            y2={RULER_PX}
            className="stroke-sky-500"
          />
        ) : (
          <line
            y1={markerPos}
            y2={markerPos}
            x1={0}
            x2={RULER_PX}
            className="stroke-sky-500"
          />
        ))}
    </svg>
  )
}
