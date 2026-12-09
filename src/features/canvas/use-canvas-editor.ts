import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react"
import { useQueries } from "@tanstack/react-query"
import { toast } from "sonner"

import type { AddChoice } from "./add-element-menu"
import {
  BAND_HEIGHT_MM,
  BAND_WIDTH_MM,
  LIMITS,
  MAX_ELEMENTS,
  SECURITY_CUT_MM,
  fromDto,
} from "./element"
import type { CanvasElement, Color, Font } from "./element"
import { FIT_PRECISION_MM, fitText, fitTexts, metricsKey } from "./fit"
import type { TextMetrics } from "./fit"
import { elementBounds, unionOf } from "./geometry"
import type { Rect } from "./geometry"
import { useHistory } from "./history"
import {
  alignIds,
  boundsOfIds,
  cloneAll,
  distributeIds,
  groupIds,
  moveIds,
  normalize,
  removeIds,
  reorder,
  ungroupIds,
  unitsOf,
  withGroups,
} from "./ops"
import type { AlignEdge, OrderMove } from "./ops"
import { loadGuides, loadSnap, saveGuides, saveSnap } from "./prefs"
import { presetElements, textMetricsQuery, useSaveLayout } from "./queries"
import type { Guides, Page, SnapSettings } from "./snap"
import { PX_PER_MM, fitView, zoomAround } from "./viewport"
import type { Size, View } from "./viewport"
import type {
  ColumnDto,
  LayoutDto_Serialize,
  WristbandDto,
} from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { useT } from "@/lib/i18n"

export const PAGE_RECT: Rect = {
  x: 0,
  y: 0,
  width: BAND_WIDTH_MM,
  height: BAND_HEIGHT_MM,
}

export type Mode = "scale" | "rotate"
export type AlignTarget = "selection" | "wristband"

// A JSON round trip through Rust can change the last digit of a float.
const comparableElements = (elements: Array<CanvasElement>) =>
  JSON.stringify(elements, (_key, value: unknown) =>
    typeof value === "number" ? Math.round(value * 1e10) / 1e10 : value
  )

const sameElements = (a: Array<CanvasElement>, b: Array<CanvasElement>) =>
  a === b || comparableElements(a) === comparableElements(b)

const newId = () => crypto.randomUUID()
const tidy = (v: number) => Math.round(v * 10000) / 10000
/** Clicks closer than this after a mode switch are a double-click's second. */
const DOUBLE_CLICK_MS = 400
const AUTOSAVE_MS = 550

/** Copied elements, kept while the app runs (any wristband). */
let clipboard: Array<CanvasElement> = []

interface Options {
  wristband: WristbandDto
  layout: LayoutDto_Serialize
  columns: ReadonlyArray<ColumnDto>
  readOnly: boolean
}

/** The canvas editor's state and every action on it. */
export function useCanvasEditor({
  wristband,
  layout,
  columns,
  readOnly,
}: Options) {
  const t = useT()
  const saved = useMemo(() => normalize(layout.elements.map(fromDto)), [layout])
  const history = useHistory(saved, sameElements)
  const elements = history.present
  const sequentialColumns = useMemo(
    () =>
      new Set(
        columns
          .filter((c) => c.kind.kind === "sequential")
          .map((c) => c.name.trim().toLowerCase())
      ),
    [columns]
  )

  // Text boxes fit their text: as wide as the column's widest value.
  const textKeys = new Map<string, { column: string; font: Font }>()
  for (const el of [...saved, ...elements]) {
    if (el.kind.kind === "text") {
      textKeys.set(metricsKey(el.column, el.kind.font), {
        column: el.column,
        font: el.kind.font,
      })
    }
  }
  const measured = useQueries({
    queries: [...textKeys.values()].map(({ column, font }) =>
      textMetricsQuery(wristband.id, column, font)
    ),
  })
  const signature = JSON.stringify(
    [...textKeys.keys()].map((key, i) => [key, measured[i]?.data ?? null])
  )
  const metrics = useMemo(() => {
    const map = new Map<string, TextMetrics>()
    const entries = JSON.parse(signature) as Array<[string, TextMetrics | null]>
    for (const [key, m] of entries) if (m) map.set(key, m)
    return map
  }, [signature])
  const { preview: replacePresent } = history
  useEffect(() => {
    if (readOnly) return
    const fitted = fitTexts(elements, metrics, sequentialColumns)
    // Part of the edit that changed the text, not an undo step of its own.
    if (fitted !== elements) replacePresent(fitted)
  }, [elements, metrics, readOnly, replacePresent, sequentialColumns])
  /** Whether the element's box follows its text. */
  const metricsFor = (el: CanvasElement) =>
    el.kind.kind === "text"
      ? metrics.get(metricsKey(el.column, el.kind.font))
      : undefined
  const fitsText = (el: CanvasElement) => metricsFor(el) !== undefined
  const baseline = useMemo(
    () => (readOnly ? saved : fitTexts(saved, metrics, sequentialColumns)),
    [saved, metrics, readOnly, sequentialColumns]
  )
  // Persist fitted panels so Generate uses the same geometry as the canvas.
  const dirty =
    !sameElements(elements, baseline) ||
    saved.some((el, i) => {
      const fitted = baseline[i]
      return (
        (fitted.kind.kind === "text" &&
          fitted.kind.fit &&
          fitted !== el &&
          !sameElements([fitted], [el])) ||
        fitted.widthMm > el.widthMm + FIT_PRECISION_MM
      )
    })
  const latest = useRef({ elements, dirty })
  useLayoutEffect(() => {
    latest.current = { elements, dirty }
  }, [elements, dirty])

  // Selection and the handles' mode.
  const [rawSelection, setRawSelection] = useState<Array<string>>([])
  const selection = useMemo(
    () => rawSelection.filter((id) => elements.some((e) => e.id === id)),
    [rawSelection, elements]
  )
  const [mode, setMode] = useState<Mode>("scale")
  const lastToggle = useRef(0)
  const select = useCallback((ids: Array<string>) => {
    setRawSelection(ids)
    setMode("scale")
  }, [])
  const toggleMode = useCallback(() => {
    const now = Date.now()
    if (now - lastToggle.current < DOUBLE_CLICK_MS) return
    lastToggle.current = now
    setMode((m) => (m === "scale" ? "rotate" : "scale"))
  }, [])
  const dragging = useRef(false)

  const edit = (next: Array<CanvasElement>, key?: string) => {
    if (!readOnly) history.set(next, key)
  }
  const units = unitsOf(elements, selection)

  const place = (added: Array<CanvasElement>) => {
    if (readOnly || added.length === 0) return
    const current = latest.current.elements
    if (current.length + added.length > MAX_ELEMENTS) {
      toast.error(t("error.canvas.maxElements"))
      return
    }
    const next = [...current, ...added]
    latest.current = { elements: next, dirty: true }
    edit(next)
    select(added.map((e) => e.id))
  }

  const add = (choice: AddChoice, column: string) => {
    const withQr = elements.some((el) => el.kind.kind === "qr")
    const preset = {
      qr: "qrPanel",
      number: "numberPanel",
      static: "staticText",
    } as const
    presetElements(wristband.id, preset[choice], column, withQr)
      .then((dtos) => place(dtos.map(fromDto)))
      .catch((error: unknown) => toast.error(commandErrorMessage(error)))
  }

  const remove = () => {
    if (readOnly || selection.length === 0) return
    edit(removeIds(elements, selection))
    select([])
  }
  const [canPaste, setCanPaste] = useState(clipboard.length > 0)
  const copy = () => {
    const chosen = elements.filter((e) => selection.includes(e.id))
    if (chosen.length === 0) return
    clipboard = chosen
    setCanPaste(true)
  }
  const cut = () => {
    if (readOnly) return
    copy()
    remove()
  }
  const paste = () => place(cloneAll(clipboard, newId))
  const duplicate = () =>
    place(
      cloneAll(
        elements.filter((e) => selection.includes(e.id)),
        newId,
        2,
        2
      )
    )
  const group = () => {
    const next = groupIds(elements, selection, newId())
    edit(next)
    select(withGroups(next, selection))
  }
  const ungroup = () => edit(ungroupIds(elements, selection))
  const order = (how: OrderMove) => edit(reorder(elements, selection, how))
  const align = (edge: AlignEdge, to?: AlignTarget) => {
    const target =
      (to ?? (units.length > 1 ? "selection" : "wristband")) === "wristband"
        ? PAGE_RECT
        : boundsOfIds(elements, selection)
    if (target) edit(alignIds(elements, selection, edge, target))
  }
  const centerOnPage = () => {
    const b = boundsOfIds(elements, selection)
    if (!b) return
    edit(
      moveIds(
        elements,
        selection,
        tidy(BAND_WIDTH_MM / 2 - (b.x + b.width / 2)),
        tidy(BAND_HEIGHT_MM / 2 - (b.y + b.height / 2))
      )
    )
  }
  const distribute = (axis: "x" | "y") =>
    edit(distributeIds(elements, selection, axis))
  const nudge = (dx: number, dy: number) => {
    if (selection.length > 0) {
      edit(moveIds(elements, selection, dx, dy), "nudge")
    }
  }
  /** The inspector's edit of one element. */
  const updateOne = (el: CanvasElement) => {
    const previous = elements.find((e) => e.id === el.id)
    const m = metricsFor(el)
    let next = el
    if (el.kind.kind === "text" && previous?.kind.kind === "text") {
      const { panel } = el
      const before = previous.panel
      const fillPanel = !!(
        panel &&
        !panel.hidden &&
        before &&
        (panel.widthMm !== before.widthMm || panel.heightMm !== before.heightMm)
      )
      if (
        panel &&
        (el.kind.sizePt !== previous.kind.sizePt ||
          el.kind.font !== previous.kind.font)
      ) {
        next = { ...el, kind: { ...el.kind, fit: "content" } }
      } else if (
        panel &&
        before &&
        (fillPanel ||
          panel.offsetXMm !== before.offsetXMm ||
          panel.offsetYMm !== before.offsetYMm)
      ) {
        next = {
          ...el,
          kind: {
            ...el.kind,
            fit: "panel",
            sizePt: fillPanel && !m ? LIMITS.sizePt[1] : el.kind.sizePt,
          },
        }
      }
      if (m) {
        next = fitText(next, m, {
          fillPanel,
          alignToPanel: el.kind.align !== previous.kind.align,
        })
      }
    }
    edit(
      elements.map((e) => (e.id === el.id ? next : e)),
      `inspect:${el.id}`
    )
  }
  const setColor = (color: Color) =>
    edit(
      elements.map((e) => (selection.includes(e.id) ? { ...e, color } : e)),
      "color"
    )
  /** Moves the selection so its bounds start at `x` and/or `y`. */
  const moveSelectionTo = (x: number | null, y: number | null) => {
    const b = boundsOfIds(elements, selection)
    if (!b) return
    edit(
      moveIds(
        elements,
        selection,
        x === null ? 0 : tidy(x - b.x),
        y === null ? 0 : tidy(y - b.y)
      ),
      "frame"
    )
  }
  const selectAll = () => select(elements.map((e) => e.id))
  /** Selects the next (1) or previous (-1) object in the stacking order. */
  const selectNext = (step: 1 | -1) => {
    const all = unitsOf(
      elements,
      elements.map((e) => e.id)
    )
    if (all.length === 0) return
    const current = all.findIndex((u) => u.some((id) => selection.includes(id)))
    const index =
      current === -1
        ? step === 1
          ? 0
          : all.length - 1
        : (current + step + all.length) % all.length
    select(all[index] ?? [])
  }

  // The view.
  const [view, setView] = useState<View>({ zoom: PX_PER_MM, x: 40, y: 40 })
  const [area, setArea] = useState<Size | null>(null)
  const lastArea = useRef<Size | null>(null)
  const resizeArea = useCallback((size: Size) => {
    const before = lastArea.current
    lastArea.current = size
    setArea(size)
    if (before) {
      // The middle of the view stays in the middle.
      setView((v) => ({
        ...v,
        x: v.x + (size.width - before.width) / 2,
        y: v.y + (size.height - before.height) / 2,
      }))
    } else {
      setView(fitView(PAGE_RECT, size))
    }
  }, [])
  const fit = (rect: Rect | null) => {
    if (area && rect) setView(fitView(rect, area))
  }
  const fitPage = () => fit(PAGE_RECT)
  const fitAll = () => fit(unionOf(elements.map(elementBounds)) ?? PAGE_RECT)
  const fitSelection = () => fit(boundsOfIds(elements, selection))
  const zoomBy = useCallback(
    (factor: number, at?: { x: number; y: number }) => {
      if (!area) return
      setView((v) =>
        zoomAround(v, factor, at ?? { x: area.width / 2, y: area.height / 2 })
      )
    },
    [area]
  )
  const zoomTo = (percent: number) =>
    zoomBy(((percent / 100) * PX_PER_MM) / view.zoom)
  const panBy = useCallback((dx: number, dy: number) => {
    setView((v) => ({ ...v, x: v.x + dx, y: v.y + dy }))
  }, [])

  // Snapping and guides, kept on this PC.
  const [snap, setSnapState] = useState<SnapSettings>(loadSnap)
  const setSnap = (patch: Partial<SnapSettings>) => {
    const next = { ...snap, ...patch }
    setSnapState(next)
    saveSnap(next)
  }
  const [guides, setGuidesState] = useState<Guides>(() =>
    loadGuides(wristband.id)
  )
  const setGuides = (next: Guides) => {
    setGuidesState(next)
    saveGuides(wristband.id, next)
  }
  const page: Page = {
    width: BAND_WIDTH_MM,
    height: BAND_HEIGHT_MM,
    cutX:
      wristband.securityCut === "left"
        ? SECURITY_CUT_MM
        : BAND_WIDTH_MM - SECURITY_CUT_MM,
  }

  // Saving.
  const { mutateAsync, isPending } = useSaveLayout()
  const pendingSave = useRef<Promise<boolean> | null>(null)
  const lastAttempt = useRef<Array<CanvasElement> | null>(null)
  const lastSaved = useRef<Array<CanvasElement> | null>(null)

  const write = useCallback(
    (snapshot: Array<CanvasElement>) => {
      lastAttempt.current = snapshot
      const pending = mutateAsync({
        wristbandId: wristband.id,
        elements: snapshot,
      })
        .then(
          () => {
            lastSaved.current = snapshot
            return true
          },
          (error: unknown) => {
            toast.error(commandErrorMessage(error))
            return false
          }
        )
        .finally(() => {
          pendingSave.current = null
        })
      pendingSave.current = pending
      return pending
    },
    [mutateAsync, wristband.id]
  )

  useEffect(() => {
    if (readOnly || !dirty || isPending || lastAttempt.current === elements)
      return
    let timer = window.setTimeout(autosave, AUTOSAVE_MS)
    function autosave() {
      if (dragging.current) {
        timer = window.setTimeout(autosave, AUTOSAVE_MS)
      } else if (!pendingSave.current && lastAttempt.current !== elements) {
        void write(elements)
      }
    }
    return () => window.clearTimeout(timer)
  }, [dirty, elements, isPending, readOnly, write])

  const save = () => {
    if (readOnly || !dirty || pendingSave.current || dragging.current) return
    void write(elements).then((ok) => {
      if (ok) toast.success(t("canvas.saved"))
    })
  }

  // Wait for the in-flight write, then flush any edits made during it.
  const saveForExit = useCallback(async () => {
    if (readOnly) return true
    for (;;) {
      if (pendingSave.current) {
        if (!(await pendingSave.current)) return false
        continue
      }
      const draft = latest.current
      const savedSnapshot = lastSaved.current
      if (
        savedSnapshot
          ? sameElements(draft.elements, savedSnapshot)
          : !draft.dirty
      ) {
        return true
      }
      if (dragging.current || !(await write(draft.elements))) return false
    }
  }, [readOnly, write])

  return {
    wristband,
    readOnly,
    elements,
    selection,
    selected: elements.filter((e) => selection.includes(e.id)),
    unitCount: units.length,
    mode,
    dirty,
    saving: isPending,
    canUndo: history.canUndo,
    canRedo: history.canRedo,
    dragging,
    page,
    fitsText,
    metricsFor,
    // Edits.
    select,
    toggleMode,
    add,
    remove,
    copy,
    cut,
    paste,
    duplicate,
    group,
    ungroup,
    order,
    align,
    centerOnPage,
    distribute,
    nudge,
    updateOne,
    setColor,
    moveSelectionTo,
    selectAll,
    selectNext,
    undo: history.undo,
    redo: history.redo,
    /** A drag starts, previews, then commits as one undo step. */
    beginDrag: history.begin,
    previewDrag: history.preview,
    commitDrag: history.commit,
    cancelDrag: history.cancel,
    save,
    saveForExit,
    canPaste,
    // View.
    view,
    setView,
    area,
    resizeArea,
    fitPage,
    fitAll,
    fitSelection,
    zoomBy,
    zoomTo,
    panBy,
    snap,
    setSnap,
    guides,
    setGuides,
  }
}

export type CanvasEditor = ReturnType<typeof useCanvasEditor>
