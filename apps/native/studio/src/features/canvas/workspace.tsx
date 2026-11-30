import { useEffect, useId, useRef, useState } from "react"
import type { PointerEvent as ReactPointerEvent, ReactNode } from "react"
import { keepPreviousData, useQuery } from "@tanstack/react-query"
import {
  ContextMenu,
  ContextMenuTrigger,
} from "@workspace/ui/components/context-menu"

import { CanvasContextMenu } from "./canvas-context-menu"
import { Ruler } from "./ruler"
import { StatusBar } from "./status-bar"
import {
  CanvasItem,
  GridLines,
  GuideLine,
  Outline,
  SelectionHandles,
  boxPoints,
} from "./workspace-layers"
import { BAND_HEIGHT_MM, BAND_WIDTH_MM, SECURITY_CUT_MM } from "./element"
import type { CanvasElement } from "./element"
import type { TextMetrics } from "./fit"
import {
  angleOf,
  containsRect,
  elementBounds,
  frameOf,
  framePoint,
  rectPoints,
} from "./geometry"
import type { Frame, Point, Rect } from "./geometry"
import {
  boundsOfIds,
  moveIds,
  rotateIds,
  scaleIds,
  snapResize,
  unitOf,
  unitsOf,
} from "./ops"
import type { Handle } from "./ops"
import { isTyping } from "./shortcuts"
import { snapRect, snapTargets } from "./snap"
import type { SnapLine, SnapTargets } from "./snap"
import type { CanvasEditor } from "./use-canvas-editor"
import { toScreen, toWorldPoint } from "./viewport"
import type { View } from "./viewport"
import { previewQuery } from "@/features/artwork/queries"
import { useT } from "@/lib/i18n"

/** Pointer travel before a press on an object becomes a move. */
const DRAG_START_PX = 3
/** Snapping reach in screen pixels. */
const SNAP_PX = 6

type Drag =
  | { kind: "pan"; origin: Point; view: View }
  | { kind: "marquee"; origin: Point; additive: boolean }
  | {
      kind: "move"
      origin: Point
      from: Point
      ids: Array<string>
      start: Array<CanvasElement>
      bounds: Rect | null
      targets: SnapTargets
      started: boolean
      /** Pressed on what was already selected: a click switches handles. */
      wasSelected: boolean
    }
  | {
      kind: "scale"
      handle: Handle
      offset: Point
      metricsFor: (el: CanvasElement) => TextMetrics | undefined
      frame: Frame
      ids: Array<string>
      start: Array<CanvasElement>
      targets: SnapTargets
    }
  | {
      kind: "rotate"
      frame: Frame
      ids: Array<string>
      start: Array<CanvasElement>
      from: number
    }
  | { kind: "guide"; axis: "x" | "y"; index: number | null }

interface GuideDraft {
  axis: "x" | "y"
  at: number
  index: number | null
  /** Over the ruler: dropping removes it. */
  remove: boolean
}

const round = (v: number, step: number) => Math.round(v / step) * step
const tidy = (v: number) => Math.round(v * 10000) / 10000

/** The artwork's render width: the shown width, in coarse steps. */
const RENDER_STEPS = [800, 1600, 2400, 3200, 4000]
const renderWidth = (shownPx: number) =>
  RENDER_STEPS.find((step) => step >= shownPx) ?? 4000

interface WorkspaceProps {
  editor: CanvasEditor
  rowNavigation: ReactNode
  children?: ReactNode
  /** Changes whenever the artwork or the wristband's settings change. */
  revision: string
  /** Each element's value for the current row; null: its column is missing; undefined: loading. */
  values: Array<string | null | undefined>
}

/**
 * The pasteboard with the wristband at its real proportions: the engine's
 * render of the artwork and the elements from the engine's outlines, with
 * rulers, guides, snapping and CorelDRAW's scale and rotate handles.
 */
export function Workspace({
  editor,
  revision,
  values,
  rowNavigation,
  children,
}: WorkspaceProps) {
  const t = useT()
  const ids = useId()
  const hatchId = `${ids}-hatch`
  const clipId = `${ids}-clip`
  const root = useRef<HTMLDivElement>(null)
  const areaRef = useRef<HTMLDivElement>(null)
  const drag = useRef<Drag | null>(null)
  const [pointer, setPointer] = useState<Point | null>(null)
  const [marquee, setMarquee] = useState<Rect | null>(null)
  const [lines, setLines] = useState<Array<SnapLine>>([])
  const [guideDraft, setGuideDraft] = useState<GuideDraft | null>(null)
  const [hoverId, setHoverId] = useState<string | null>(null)
  const [space, setSpace] = useState(false)
  const [panning, setPanning] = useState(false)
  const { view, area, elements, selection, readOnly, guides, wristband } =
    editor
  const { resizeArea, zoomBy, panBy } = editor

  // The area's size drives the view.
  useEffect(() => {
    const el = areaRef.current
    if (!el) return
    const observer = new ResizeObserver(([entry]) => {
      resizeArea({
        width: entry.contentRect.width,
        height: entry.contentRect.height,
      })
    })
    observer.observe(el)
    return () => observer.disconnect()
  }, [resizeArea])

  // Wheel: zoom at the cursor; Shift sideways, Alt up and down.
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
        panBy(-(dy || dx), 0)
      } else if (event.altKey) {
        panBy(0, -dy)
      } else if (!event.ctrlKey && Math.abs(dx) > Math.abs(dy)) {
        panBy(-dx, 0)
      } else {
        zoomBy(Math.exp(-dy * 0.0015), {
          x: event.clientX - box.left,
          y: event.clientY - box.top,
        })
      }
    }
    el.addEventListener("wheel", onWheel, { passive: false })
    return () => el.removeEventListener("wheel", onWheel)
  }, [zoomBy, panBy])

  // Space held: the hand. Escape during a drag: undo the drag.
  useEffect(() => {
    const down = (event: KeyboardEvent) => {
      if (event.key === "Escape" && drag.current) {
        event.preventDefault()
        cancelDrag()
        return
      }
      if (event.code !== "Space" || isTyping(event.target)) return
      const target = event.target
      const onPage =
        target === document.body ||
        (target instanceof Element && target.closest("[data-workspace]"))
      if (!onPage) return
      event.preventDefault()
      setSpace(true)
    }
    const up = (event: KeyboardEvent) => {
      if (event.code === "Space") setSpace(false)
    }
    const blur = () => setSpace(false)
    window.addEventListener("keydown", down)
    window.addEventListener("keyup", up)
    window.addEventListener("blur", blur)
    return () => {
      window.removeEventListener("keydown", down)
      window.removeEventListener("keyup", up)
      window.removeEventListener("blur", blur)
    }
  })

  const rulerTop = view.y
  const local = (event: { clientX: number; clientY: number }): Point => {
    const box = areaRef.current?.getBoundingClientRect()
    return box
      ? { x: event.clientX - box.left, y: event.clientY - box.top }
      : { x: 0, y: 0 }
  }
  const world = (p: Point) => toWorldPoint(view, p)

  const targetsFor = (moving: Array<string>) =>
    snapTargets(
      elements.filter((e) => !moving.includes(e.id)).map(elementBounds),
      editor.snap,
      guides,
      editor.page
    )

  const endDrag = () => {
    drag.current = null
    editor.dragging.current = false
    setLines([])
    setMarquee(null)
    setGuideDraft(null)
    setPanning(false)
  }

  function cancelDrag() {
    const d = drag.current
    if (d && (d.kind === "move" || d.kind === "scale" || d.kind === "rotate")) {
      editor.cancelDrag()
    }
    endDrag()
  }

  const onPointerDown = (event: ReactPointerEvent<HTMLDivElement>) => {
    const target = event.target as Element
    const p = local(event)
    const elementId =
      target.closest("[data-element]")?.getAttribute("data-element") ?? null

    if (event.button === 2) {
      // The right-click menu acts on what is under the pointer.
      if (elementId && !selection.includes(elementId)) {
        editor.select(event.ctrlKey ? [elementId] : unitOf(elements, elementId))
      }
      return
    }
    if (event.button !== 0 && event.button !== 1) return
    root.current?.focus({ preventScroll: true })
    const capture = () => {
      try {
        root.current?.setPointerCapture(event.pointerId)
      } catch {
        // The pointer is gone already; the drag ends on pointer up.
      }
    }

    if (event.button === 1 || space) {
      event.preventDefault()
      capture()
      drag.current = { kind: "pan", origin: p, view }
      setPanning(true)
      return
    }

    const handle = target.closest("[data-handle]")?.getAttribute("data-handle")
    if (handle && !readOnly) {
      const [kind = "", u = "0", v = "0"] = handle.split(":")
      const frame = frameOf(elements, selection)
      if (!frame) return
      capture()
      editor.beginDrag(elements)
      editor.dragging.current = true
      if (kind === "scale") {
        const corner = { u: Number(u), v: Number(v) }
        const grip = framePoint(frame, corner.u, corner.v)
        const down = world(p)
        drag.current = {
          kind: "scale",
          handle: corner,
          offset: { x: grip.x - down.x, y: grip.y - down.y },
          metricsFor: editor.metricsFor,
          frame,
          ids: selection,
          start: elements,
          targets: targetsFor(selection),
        }
      } else {
        const w = world(p)
        drag.current = {
          kind: "rotate",
          frame,
          ids: selection,
          start: elements,
          from: angleOf({ x: w.x - frame.center.x, y: w.y - frame.center.y }),
        }
      }
      return
    }

    const guide = target.closest("[data-guide]")?.getAttribute("data-guide")
    if (guide) {
      const [axis = "x", index = "0"] = guide.split(":")
      capture()
      drag.current = {
        kind: "guide",
        axis: axis === "y" ? "y" : "x",
        index: Number(index),
      }
      return
    }
    const ruler = target.closest("[data-ruler]")?.getAttribute("data-ruler")
    if (ruler) {
      capture()
      // The top ruler gives a horizontal guide, the left one a vertical.
      drag.current = {
        kind: "guide",
        axis: ruler === "top" ? "y" : "x",
        index: null,
      }
      return
    }

    if (elementId) {
      const ctrl = event.ctrlKey || event.metaKey
      const unit = ctrl ? [elementId] : unitOf(elements, elementId)
      const inSelection = unit.every((id) => selection.includes(id))
      // Ctrl+click picks the member alone, even inside a selected group.
      const all = ctrl ? inSelection && selection.length === 1 : inSelection
      let next = selection
      if (event.shiftKey) {
        next = inSelection
          ? selection.filter((id) => !unit.includes(id))
          : [...selection, ...unit.filter((id) => !selection.includes(id))]
        editor.select(next)
      } else if (!all) {
        next = unit
        editor.select(unit)
      }
      if (readOnly || !unit.some((id) => next.includes(id))) return
      capture()
      drag.current = {
        kind: "move",
        origin: p,
        from: world(p),
        ids: next,
        start: elements,
        bounds: boundsOfIds(elements, next),
        targets: targetsFor(next),
        started: false,
        wasSelected: all && !event.shiftKey,
      }
      return
    }

    if (target.closest("[data-area]")) {
      capture()
      drag.current = { kind: "marquee", origin: p, additive: event.shiftKey }
    }
  }

  const onPointerMove = (event: ReactPointerEvent<HTMLDivElement>) => {
    const p = local(event)
    const w = world(p)
    setPointer(w)
    const d = drag.current
    if (!d) {
      const id =
        (event.target as Element)
          .closest("[data-element]")
          ?.getAttribute("data-element") ?? null
      if (id !== hoverId) setHoverId(id)
      return
    }
    const tolerance = SNAP_PX / view.zoom
    const free = event.altKey
    switch (d.kind) {
      case "pan":
        editor.setView({
          ...d.view,
          x: d.view.x + p.x - d.origin.x,
          y: d.view.y + p.y - d.origin.y,
        })
        return
      case "marquee":
        setMarquee({
          x: Math.min(d.origin.x, p.x),
          y: Math.min(d.origin.y, p.y),
          width: Math.abs(p.x - d.origin.x),
          height: Math.abs(p.y - d.origin.y),
        })
        return
      case "move": {
        if (!d.started) {
          if (Math.hypot(p.x - d.origin.x, p.y - d.origin.y) < DRAG_START_PX) {
            return
          }
          d.started = true
          editor.beginDrag(d.start)
          editor.dragging.current = true
        }
        let dx = w.x - d.from.x
        let dy = w.y - d.from.y
        // Ctrl: straight across or straight down.
        const lockX = event.ctrlKey && Math.abs(dy) > Math.abs(dx)
        const lockY = event.ctrlKey && !lockX
        if (lockX) dx = 0
        if (lockY) dy = 0
        let snappedX = false
        let snappedY = false
        const found: Array<SnapLine> = []
        if (!free && d.bounds) {
          const s = snapRect(
            { ...d.bounds, x: d.bounds.x + dx, y: d.bounds.y + dy },
            d.targets,
            tolerance
          )
          for (const line of s.lines) {
            if (line.axis === "x" && !lockX) {
              dx += s.dx
              snappedX = true
              found.push(line)
            }
            if (line.axis === "y" && !lockY) {
              dy += s.dy
              snappedY = true
              found.push(line)
            }
          }
        }
        if (!snappedX) dx = round(dx, 0.01)
        if (!snappedY) dy = round(dy, 0.01)
        setLines(found)
        editor.previewDrag(moveIds(d.start, d.ids, tidy(dx), tidy(dy)))
        return
      }
      case "scale": {
        const q = { x: w.x + d.offset.x, y: w.y + d.offset.y }
        const result = free
          ? {
              elements: scaleIds(
                d.start,
                d.ids,
                d.frame,
                d.handle,
                q,
                event.shiftKey,
                event.ctrlKey,
                d.metricsFor
              ),
              lines: [],
            }
          : snapResize(
              d.start,
              d.ids,
              d.frame,
              d.handle,
              q,
              event.shiftKey,
              event.ctrlKey,
              d.targets,
              tolerance,
              d.metricsFor
            )
        setLines(result.lines)
        editor.previewDrag(result.elements)
        return
      }
      case "rotate": {
        const now = angleOf({
          x: w.x - d.frame.center.x,
          y: w.y - d.frame.center.y,
        })
        let turned = d.frame.rotationDeg + now - d.from
        // Ctrl: 15° steps.
        if (event.ctrlKey) turned = round(turned, 15)
        const delta = round(turned - d.frame.rotationDeg, 0.01)
        editor.previewDrag(rotateIds(d.start, d.ids, d.frame.center, delta))
        return
      }
      case "guide": {
        const at = round(d.axis === "x" ? w.x : w.y, 0.1)
        const remove = d.axis === "x" ? p.x < 0 : p.y < 0
        setGuideDraft({ axis: d.axis, at: tidy(at), index: d.index, remove })
        return
      }
    }
  }

  const onPointerUp = (event: ReactPointerEvent<HTMLDivElement>) => {
    const d = drag.current
    if (root.current?.hasPointerCapture(event.pointerId)) {
      root.current.releasePointerCapture(event.pointerId)
    }
    if (!d) return
    switch (d.kind) {
      case "move":
        if (d.started) editor.commitDrag()
        else if (d.wasSelected) editor.toggleMode()
        break
      case "scale":
      case "rotate":
        editor.commitDrag()
        break
      case "marquee": {
        if (marquee && marquee.width > DRAG_START_PX) {
          const a = world({ x: marquee.x, y: marquee.y })
          const b = world({
            x: marquee.x + marquee.width,
            y: marquee.y + marquee.height,
          })
          const box = { x: a.x, y: a.y, width: b.x - a.x, height: b.y - a.y }
          const inside = unitsOf(
            elements,
            elements.map((e) => e.id)
          )
            .filter((unit) => {
              const bounds = boundsOfIds(elements, unit)
              return bounds !== null && containsRect(box, bounds)
            })
            .flat()
          editor.select(
            d.additive
              ? [
                  ...selection,
                  ...inside.filter((id) => !selection.includes(id)),
                ]
              : inside
          )
        } else if (!d.additive) {
          editor.select([])
        }
        break
      }
      case "guide": {
        if (guideDraft) {
          const list = [...guides[guideDraft.axis]]
          if (guideDraft.index === null) {
            if (!guideDraft.remove) list.push(guideDraft.at)
          } else if (guideDraft.remove) {
            list.splice(guideDraft.index, 1)
          } else {
            list[guideDraft.index] = guideDraft.at
          }
          editor.setGuides({ ...guides, [guideDraft.axis]: list })
        }
        break
      }
      case "pan":
        break
    }
    endDrag()
  }

  // What the overlay shows.
  const frame = frameOf(elements, selection)
  const onlySelected = editor.selected.length === 1 ? editor.selected[0] : null
  const panelSized =
    onlySelected?.kind.kind === "text" &&
    onlySelected.panel &&
    !onlySelected.panel.hidden
  const selectionMembers =
    selection.length > 1 ? elements.filter((e) => selection.includes(e.id)) : []
  const hoverUnit =
    hoverId && !selection.includes(hoverId) ? unitOf(elements, hoverId) : []
  const hoverBounds =
    hoverUnit.length > 0 ? boundsOfIds(elements, hoverUnit) : null
  const cutX =
    wristband.securityCut === "left" ? 0 : BAND_WIDTH_MM - SECURITY_CUT_MM
  const band = {
    a: toScreen(view, { x: 0, y: 0 }),
    b: toScreen(view, { x: BAND_WIDTH_MM, y: BAND_HEIGHT_MM }),
  }
  const shownWidth = (band.b.x - band.a.x) * window.devicePixelRatio
  const artwork = useQuery({
    ...previewQuery(wristband.id, renderWidth(shownWidth), revision),
    placeholderData: keepPreviousData,
    enabled: area !== null,
  })

  const cursor = panning
    ? "grabbing"
    : space
      ? "grab"
      : guideDraft
        ? guideDraft.axis === "x"
          ? "col-resize"
          : "row-resize"
        : undefined

  const mm = (v: number) =>
    t.number(v, { minimumFractionDigits: 2, maximumFractionDigits: 2 })

  const drawing = (
    <div
      ref={root}
      data-workspace
      tabIndex={0}
      aria-label={t("canvas.canvas")}
      className="row-span-2 grid min-h-0 min-w-0 grid-cols-[20px_minmax(0,1fr)] grid-rows-subgrid outline-none select-none"
      style={{ cursor }}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onPointerCancel={() => cancelDrag()}
      onPointerLeave={() => {
        if (!drag.current) {
          setPointer(null)
          setHoverId(null)
        }
      }}
      onAuxClick={(event) => event.preventDefault()}
    >
      <div className="border-r border-b bg-card" />
      <div
        data-ruler="top"
        className="relative cursor-row-resize overflow-hidden border-b bg-card"
      >
        {area && (
          <Ruler
            side="top"
            length={area.width}
            offset={view.x}
            zoom={view.zoom}
            marker={pointer?.x ?? null}
          />
        )}
      </div>
      <div
        data-ruler="left"
        className="relative cursor-col-resize overflow-hidden border-r bg-card"
      >
        {area && (
          <Ruler
            side="left"
            length={area.height}
            offset={rulerTop}
            zoom={view.zoom}
            marker={pointer?.y ?? null}
          />
        )}
      </div>
      <ContextMenu>
        <ContextMenuTrigger
          render={
            <div
              ref={areaRef}
              data-area
              className="relative overflow-hidden bg-muted/60 data-sampling-color:cursor-(--eyedropper-cursor) data-sampling-color:**:cursor-(--eyedropper-cursor)! dark:bg-muted/30"
            />
          }
        >
          {area && (
            <svg
              width={area.width}
              height={area.height}
              className="absolute inset-0 block touch-none"
            >
              <defs>
                <pattern
                  id={hatchId}
                  width={6}
                  height={6}
                  patternUnits="userSpaceOnUse"
                  patternTransform={`rotate(45) scale(${1 / view.zoom})`}
                >
                  <line
                    x1={0}
                    y1={0}
                    x2={0}
                    y2={6}
                    className="stroke-destructive"
                    strokeWidth={1}
                  />
                </pattern>
                <clipPath id={clipId}>
                  <rect width={BAND_WIDTH_MM} height={BAND_HEIGHT_MM} />
                </clipPath>
              </defs>
              <g
                transform={`translate(${view.x} ${view.y}) scale(${view.zoom})`}
              >
                <rect
                  x={2 / view.zoom}
                  y={3 / view.zoom}
                  width={BAND_WIDTH_MM}
                  height={BAND_HEIGHT_MM}
                  className="fill-black/15"
                />
                <rect
                  data-color-band
                  data-color-source
                  width={BAND_WIDTH_MM}
                  height={BAND_HEIGHT_MM}
                  fill="#ffffff"
                />
                {artwork.data && (
                  <image
                    data-color-source
                    href={`data:image/png;base64,${artwork.data.pngBase64}`}
                    width={BAND_WIDTH_MM}
                    height={BAND_HEIGHT_MM}
                    preserveAspectRatio="none"
                    aria-label={t("artwork.previewOf", {
                      name: wristband.name,
                    })}
                  />
                )}
                <rect
                  x={cutX}
                  width={SECURITY_CUT_MM}
                  height={BAND_HEIGHT_MM}
                  fill={`url(#${hatchId})`}
                  opacity={0.7}
                  pointerEvents="none"
                />
                {editor.snap.showGrid && (
                  <g clipPath={`url(#${clipId})`} pointerEvents="none">
                    <GridLines zoom={view.zoom} stepMm={editor.snap.gridMm} />
                  </g>
                )}
                {/* Off the wristband nothing prints: shown faintly there. */}
                <g opacity={0.3}>
                  {elements.map((el, i) => (
                    <CanvasItem
                      key={el.id}
                      element={el}
                      value={values[i]}
                      interactive
                      readOnly={readOnly}
                    />
                  ))}
                </g>
                <g
                  data-color-source
                  clipPath={`url(#${clipId})`}
                  pointerEvents="none"
                >
                  {elements.map((el, i) => (
                    <CanvasItem
                      key={el.id}
                      element={el}
                      value={values[i]}
                      interactive={false}
                      readOnly={readOnly}
                    />
                  ))}
                </g>
                <rect
                  width={BAND_WIDTH_MM}
                  height={BAND_HEIGHT_MM}
                  fill="none"
                  className="stroke-foreground/25"
                  strokeWidth={1}
                  vectorEffect="non-scaling-stroke"
                  pointerEvents="none"
                />
              </g>

              {/* Screen space: guides, snap lines, selection. */}
              {(["x", "y"] as const).map((axis) =>
                guides[axis].map((at, index) =>
                  guideDraft?.axis === axis &&
                  guideDraft.index === index ? null : (
                    <GuideLine
                      key={`${axis}-${index}`}
                      axis={axis}
                      at={at}
                      index={index}
                      view={view}
                      width={area.width}
                      height={area.height}
                    />
                  )
                )
              )}
              {guideDraft && !guideDraft.remove && (
                <GuideLine
                  axis={guideDraft.axis}
                  at={guideDraft.at}
                  index={null}
                  view={view}
                  width={area.width}
                  height={area.height}
                />
              )}
              {lines.map((line) => {
                const s = toScreen(view, { x: line.at, y: line.at })
                return line.axis === "x" ? (
                  <line
                    key={`snap-x-${line.at}`}
                    x1={s.x}
                    x2={s.x}
                    y1={0}
                    y2={area.height}
                    className="stroke-fuchsia-500"
                    strokeWidth={1}
                    pointerEvents="none"
                  />
                ) : (
                  <line
                    key={`snap-y-${line.at}`}
                    y1={s.y}
                    y2={s.y}
                    x1={0}
                    x2={area.width}
                    className="stroke-fuchsia-500"
                    strokeWidth={1}
                    pointerEvents="none"
                  />
                )
              })}
              {hoverBounds && (
                <Outline
                  points={rectPoints(hoverBounds).map((p) => toScreen(view, p))}
                  dashed={false}
                />
              )}
              {selectionMembers.map((el) => (
                <Outline
                  key={el.id}
                  points={boxPoints(el).map((p) => toScreen(view, p))}
                  dashed
                />
              ))}
              {frame && (
                <SelectionHandles
                  frame={frame}
                  view={view}
                  sides={
                    !!panelSized ||
                    !onlySelected ||
                    !editor.fitsText(onlySelected)
                  }
                  mode={editor.mode}
                  readOnly={readOnly}
                />
              )}
              {marquee && (
                <rect
                  x={marquee.x}
                  y={marquee.y}
                  width={marquee.width}
                  height={marquee.height}
                  className="fill-sky-500/10 stroke-sky-500"
                  strokeDasharray="4 3"
                  pointerEvents="none"
                />
              )}
            </svg>
          )}
          <div className="pointer-events-none absolute bottom-2 left-2 flex gap-3 rounded-md border bg-card px-2 py-1 text-xs text-muted-foreground tabular-nums">
            <span className="min-w-[11ch]">
              X {pointer ? `${mm(pointer.x)} mm` : "—"}
            </span>
            <span className="min-w-[11ch]">
              Y {pointer ? `${mm(pointer.y)} mm` : "—"}
            </span>
          </div>
        </ContextMenuTrigger>
        <CanvasContextMenu editor={editor} />
      </ContextMenu>
    </div>
  )

  return (
    <div className="relative grid min-h-0 min-w-0 grid-cols-[minmax(0,1fr)] grid-rows-[20px_minmax(0,1fr)_auto]">
      {drawing}
      {children}
      <StatusBar editor={editor} rowNavigation={rowNavigation} />
    </div>
  )
}
