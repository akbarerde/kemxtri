import { useEffect, useRef, useState } from "react"
import type { PointerEvent as ReactPointerEvent, ReactNode } from "react"
import {
  IconChevronDown,
  IconLoader2,
  IconZoomIn,
  IconZoomOut,
} from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuShortcut,
  DropdownMenuTrigger,
} from "@workspace/ui/components/dropdown-menu"
import { Skeleton } from "@workspace/ui/components/skeleton"
import { cn } from "@workspace/ui/lib/utils"

import type { Point } from "./geometry"
import { ToolButton } from "./toolbar"
import {
  PX_PER_MM,
  ZOOM_PRESETS,
  fitView,
  toWorldPoint,
  zoomAround,
  zoomPercent,
} from "./viewport"
import type { Size, View } from "./viewport"
import { useT } from "@/lib/i18n"

/** Render widths asked of the engine: the shown width, in coarse steps. */
const RENDER_STEPS = [800, 1600, 2400, 3200, 4000]
const FIT_MARGIN_PX = 24

interface OutputViewerProps {
  /** The output's size in mm (a sheet or a wristband). */
  widthMm: number
  heightMm: number
  /** The engine's render (base64 PNG); null until the first arrives. */
  png: string | null
  /** The render's width in pixels. */
  pngWidthPx: number | null
  /** A sharper render is on its way. */
  fetching: boolean
  error: string | null
  alt: string
  /** The render width the zoom needs. */
  onRenderWidth: (px: number) => void
  onPrevious?: () => void
  onNext?: () => void
  /** Controls at the start of the toolbar (view, navigator). */
  toolbar: ReactNode
}

/**
 * The output to inspect: wheel zooms at the pointer, dragging pans,
 * double-click zooms in (Shift: out); + − 0 1 and ← → from the keyboard.
 * The engine renders again, sharper, as the zoom grows.
 */
export function OutputViewer({
  widthMm,
  heightMm,
  png,
  pngWidthPx,
  fetching,
  error,
  alt,
  onRenderWidth,
  onPrevious,
  onNext,
  toolbar,
}: OutputViewerProps) {
  const t = useT()
  const root = useRef<HTMLDivElement>(null)
  const areaRef = useRef<HTMLDivElement>(null)
  const [area, setArea] = useState<Size | null>(null)
  const [view, setView] = useState<View>({ zoom: PX_PER_MM, x: 0, y: 0 })
  const [pointer, setPointer] = useState<Point | null>(null)
  const [panning, setPanning] = useState(false)
  const pan = useRef<{ origin: Point; view: View } | null>(null)
  const page = { x: 0, y: 0, width: widthMm, height: heightMm }
  const fit = (size: Size | null = area) => {
    if (size) setView(fitView(page, size, FIT_MARGIN_PX))
  }

  // Fit on the first measure; keep the middle in the middle on resizes.
  const lastArea = useRef<Size | null>(null)
  useEffect(() => {
    const el = areaRef.current
    if (!el) return
    const observer = new ResizeObserver(([entry]) => {
      const size = {
        width: entry.contentRect.width,
        height: entry.contentRect.height,
      }
      const before = lastArea.current
      lastArea.current = size
      setArea(size)
      if (before) {
        setView((v) => ({
          ...v,
          x: v.x + (size.width - before.width) / 2,
          y: v.y + (size.height - before.height) / 2,
        }))
      } else {
        setView(
          fitView(
            { x: 0, y: 0, width: widthMm, height: heightMm },
            size,
            FIT_MARGIN_PX
          )
        )
      }
    })
    observer.observe(el)
    return () => observer.disconnect()
  }, [widthMm, heightMm])

  // The keyboard goes to the viewer when it opens.
  useEffect(() => {
    root.current?.focus({ preventScroll: true })
  }, [])

  // Wheel: zoom at the pointer; Shift sideways, Alt up and down.
  useEffect(() => {
    const el = areaRef.current
    if (!el) return
    const onWheel = (event: WheelEvent) => {
      event.preventDefault()
      const box = el.getBoundingClientRect()
      const unit =
        event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? box.height : 1
      const dx = event.deltaX * unit
      const dy = event.deltaY * unit
      if (event.shiftKey) {
        setView((v) => ({ ...v, x: v.x - (dy || dx) }))
      } else if (event.altKey) {
        setView((v) => ({ ...v, y: v.y - dy }))
      } else if (!event.ctrlKey && Math.abs(dx) > Math.abs(dy)) {
        setView((v) => ({ ...v, x: v.x - dx }))
      } else {
        const at = { x: event.clientX - box.left, y: event.clientY - box.top }
        setView((v) => zoomAround(v, Math.exp(-dy * 0.0015), at))
      }
    }
    el.addEventListener("wheel", onWheel, { passive: false })
    return () => el.removeEventListener("wheel", onWheel)
  }, [])

  // Ask for a render as sharp as the screen shows it.
  const shownPx = widthMm * view.zoom * window.devicePixelRatio
  const wanted = RENDER_STEPS.find((step) => step >= shownPx) ?? 4000
  useEffect(() => {
    onRenderWidth(wanted)
  }, [wanted, onRenderWidth])

  const center = () =>
    area ? { x: area.width / 2, y: area.height / 2 } : { x: 0, y: 0 }
  const zoomBy = (factor: number, at: Point = center()) =>
    setView((v) => zoomAround(v, factor, at))
  const zoomTo = (percent: number) =>
    zoomBy(((percent / 100) * PX_PER_MM) / view.zoom)

  const local = (event: { clientX: number; clientY: number }): Point => {
    const box = areaRef.current?.getBoundingClientRect()
    return box
      ? { x: event.clientX - box.left, y: event.clientY - box.top }
      : { x: 0, y: 0 }
  }

  const onPointerDown = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (event.button !== 0 && event.button !== 1) return
    event.preventDefault()
    root.current?.focus({ preventScroll: true })
    try {
      areaRef.current?.setPointerCapture(event.pointerId)
    } catch {
      // The pointer is gone already.
    }
    pan.current = { origin: local(event), view }
    setPanning(true)
  }
  const onPointerMove = (event: ReactPointerEvent<HTMLDivElement>) => {
    const p = local(event)
    setPointer(toWorldPoint(view, p))
    const start = pan.current
    if (!start) return
    setView({
      ...start.view,
      x: start.view.x + p.x - start.origin.x,
      y: start.view.y + p.y - start.origin.y,
    })
  }
  const endPan = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (areaRef.current?.hasPointerCapture(event.pointerId)) {
      areaRef.current.releasePointerCapture(event.pointerId)
    }
    pan.current = null
    setPanning(false)
  }

  const onKeyDown = (event: React.KeyboardEvent) => {
    if (event.ctrlKey || event.metaKey || event.altKey) return
    const run = (action: () => void) => {
      event.preventDefault()
      action()
    }
    switch (event.key) {
      case "+":
      case "=":
        return run(() => zoomBy(1.25))
      case "-":
        return run(() => zoomBy(0.8))
      case "0":
        return run(() => fit())
      case "1":
        return run(() => zoomTo(100))
      case "ArrowLeft":
      case "PageUp":
        if (onPrevious) run(onPrevious)
        return
      case "ArrowRight":
      case "PageDown":
        if (onNext) run(onNext)
        return
    }
  }

  const mm = (v: number) =>
    t.number(v, { minimumFractionDigits: 2, maximumFractionDigits: 2 })
  const inside =
    pointer !== null &&
    pointer.x >= 0 &&
    pointer.y >= 0 &&
    pointer.x <= widthMm &&
    pointer.y <= heightMm
  // Past two screen pixels per image pixel, show the pixels as they are.
  const pixelated =
    pngWidthPx !== null &&
    (widthMm * view.zoom * window.devicePixelRatio) / pngWidthPx > 2

  return (
    <div
      ref={root}
      tabIndex={0}
      onKeyDown={onKeyDown}
      className="flex min-h-[20rem] min-w-0 flex-1 flex-col overflow-hidden rounded-lg border outline-none focus-visible:ring-2 focus-visible:ring-ring"
    >
      <div className="flex flex-wrap items-center gap-2 border-b bg-card px-2 py-1.5">
        {toolbar}
        <div className="ml-auto flex items-center gap-1">
          <ToolButton
            label={t("canvas.zoomOut")}
            shortcut="−"
            onClick={() => zoomBy(0.8)}
          >
            <IconZoomOut />
          </ToolButton>
          <DropdownMenu>
            <DropdownMenuTrigger
              render={
                <Button
                  variant="ghost"
                  size="sm"
                  className="w-20 justify-between tabular-nums"
                  aria-label={t("canvas.zoomLevel")}
                />
              }
            >
              {t.number(zoomPercent(view), { maximumFractionDigits: 0 })}%
              <IconChevronDown data-icon="inline-end" />
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="w-52">
              <DropdownMenuGroup>
                <DropdownMenuItem onClick={() => fit()}>
                  {t("canvas.fitView")}
                  <DropdownMenuShortcut>0</DropdownMenuShortcut>
                </DropdownMenuItem>
                <DropdownMenuItem onClick={() => zoomTo(100)}>
                  {t("canvas.actualSize")}
                  <DropdownMenuShortcut>1</DropdownMenuShortcut>
                </DropdownMenuItem>
              </DropdownMenuGroup>
              <DropdownMenuSeparator />
              <DropdownMenuGroup>
                {ZOOM_PRESETS.map((preset) => (
                  <DropdownMenuItem key={preset} onClick={() => zoomTo(preset)}>
                    {t.number(preset)}%
                  </DropdownMenuItem>
                ))}
              </DropdownMenuGroup>
            </DropdownMenuContent>
          </DropdownMenu>
          <ToolButton
            label={t("canvas.zoomIn")}
            shortcut="+"
            onClick={() => zoomBy(1.25)}
          >
            <IconZoomIn />
          </ToolButton>
          <Button variant="outline" size="sm" onClick={() => fit()}>
            {t("canvas.fitView")}
          </Button>
        </div>
      </div>
      <div
        ref={areaRef}
        className={cn(
          "relative min-h-0 flex-1 touch-none overflow-hidden bg-muted/60 select-none dark:bg-muted/30",
          panning ? "cursor-grabbing" : "cursor-grab"
        )}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={endPan}
        onPointerCancel={endPan}
        onPointerLeave={() => {
          if (!pan.current) setPointer(null)
        }}
        onDoubleClick={(event) =>
          zoomBy(event.shiftKey ? 0.5 : 2, local(event))
        }
      >
        {png ? (
          <img
            src={`data:image/png;base64,${png}`}
            alt={alt}
            draggable={false}
            data-slot="output-image"
            className="absolute max-w-none bg-white shadow-md ring-1 ring-foreground/10"
            style={{
              left: view.x,
              top: view.y,
              width: widthMm * view.zoom,
              height: heightMm * view.zoom,
              imageRendering: pixelated ? "pixelated" : "auto",
            }}
          />
        ) : error ? (
          <p className="p-4 text-sm text-destructive" role="alert">
            {error}
          </p>
        ) : (
          <Skeleton
            className="absolute rounded-sm"
            style={{
              left: view.x,
              top: view.y,
              width: widthMm * view.zoom,
              height: heightMm * view.zoom,
            }}
          />
        )}
        {png && fetching && (
          <span
            className="absolute top-2 right-2 flex items-center gap-1.5 rounded-md bg-background/85 px-2 py-1 text-xs text-muted-foreground"
            role="status"
          >
            <IconLoader2 className="size-3.5 motion-safe:animate-spin" />
            {t("canvas.rendering")}
          </span>
        )}
      </div>
      <div className="flex h-6 min-w-0 items-center gap-4 border-t bg-card px-3 text-xs text-muted-foreground tabular-nums">
        <span className="w-24 shrink-0">
          X {inside ? `${mm(pointer.x)} mm` : "—"}
        </span>
        <span className="w-24 shrink-0">
          Y {inside ? `${mm(pointer.y)} mm` : "—"}
        </span>
        <span className="truncate">{t("canvas.previewHint")}</span>
        <span className="ml-auto shrink-0">
          {t.number(zoomPercent(view), { maximumFractionDigits: 0 })}%
        </span>
      </div>
    </div>
  )
}
