import {
  keepPreviousData,
  queryOptions,
  useMutation,
  useQueryClient,
} from "@tanstack/react-query"

import type { CanvasElement, Font } from "./element"
import type { TextMetrics } from "./fit"
import { commands } from "@/lib/ipc/bindings"
import type { ElementDto_Deserialize, PresetDto } from "@/lib/ipc/bindings"

export const layoutQuery = (wristbandId: string) =>
  queryOptions({
    queryKey: ["layout", wristbandId],
    queryFn: () => commands.getLayout(wristbandId),
  })

/** An element as the commands take it. */
export const toDto = (el: CanvasElement): ElementDto_Deserialize => ({
  ...el,
  panel: el.panel,
  kind: el.kind,
})

/**
 * The engine's outline of one element for its value. Only what changes the
 * outline is in the key: position, rotation, color and panel are applied
 * on the canvas.
 */
export const shapeQuery = (el: CanvasElement, value: string) =>
  queryOptions({
    queryKey: [
      "shape",
      el.kind,
      el.kind.kind === "text" &&
        el.kind.fit === "fillPanel" &&
        !!el.panel &&
        !el.panel.hidden,
      el.widthMm,
      el.kind.kind === "qr" ? el.widthMm : el.heightMm,
      value,
    ],
    queryFn: async () =>
      (await commands.elementShapes([toDto(el)], [value]))[0] ?? null,
    staleTime: Infinity,
    placeholderData: keepPreviousData,
  })

/**
 * A column's advance and outline measurements at 1 pt in `font`.
 * Read them again whenever the canvas opens because the data may have changed.
 */
export const textMetricsQuery = (
  wristbandId: string,
  column: string,
  font: Font
) =>
  queryOptions({
    queryKey: ["text-metrics", wristbandId, column.trim().toLowerCase(), font],
    queryFn: async (): Promise<TextMetrics | null> => {
      const m = await commands.textMetrics(wristbandId, column, font)
      if (
        m?.widthPerPtMm == null ||
        m.capHeightPerPtMm == null ||
        m.inkWidthPerPtMm == null ||
        m.inkHeightPerPtMm == null
      ) {
        return null
      }
      return {
        widthPerPtMm: m.widthPerPtMm,
        capHeightPerPtMm: m.capHeightPerPtMm,
        inkWidthPerPtMm: m.inkWidthPerPtMm,
        inkHeightPerPtMm: m.inkHeightPerPtMm,
      }
    },
  })

/** The elements of a standard preset for the wristband's security cut. */
export const presetElements = (
  wristbandId: string,
  preset: PresetDto,
  column: string,
  withQr: boolean
) => commands.layoutPresets(wristbandId, preset, column, withQr)

/**
 * Saves the layout and refreshes lists whose wristband status can change.
 */
export function useSaveLayout() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: ({
      wristbandId,
      elements,
    }: {
      wristbandId: string
      elements: Array<CanvasElement>
    }) => commands.saveLayout(wristbandId, elements.map(toDto)),
    onSuccess: (layout) => {
      queryClient.setQueryData(layoutQuery(layout.wristbandId).queryKey, layout)
      for (const queryKey of [["wristbands"], ["projects"], ["dashboard"]]) {
        void queryClient.invalidateQueries({ queryKey })
      }
    },
  })
}

/** Row `rowNo` rendered with the current canvas. */
export const recordPreviewQuery = (
  wristbandId: string,
  rowNo: number,
  widthPx: number,
  elements: ReadonlyArray<CanvasElement>
) =>
  queryOptions({
    queryKey: ["record-preview", wristbandId, rowNo, widthPx, elements],
    queryFn: () =>
      commands.recordPreview(wristbandId, rowNo, widthPx, elements.map(toDto)),
    placeholderData: keepPreviousData,
    // Rendered again on every open: the data or artwork may have changed.
    gcTime: 0,
  })

/** Sheet `sheetNo` rendered with the current canvas. */
export const sheetPreviewQuery = (
  wristbandId: string,
  sheetNo: number,
  widthPx: number,
  elements: ReadonlyArray<CanvasElement>
) =>
  queryOptions({
    queryKey: ["sheet-preview", wristbandId, sheetNo, widthPx, elements],
    queryFn: () =>
      commands.sheetPreview(wristbandId, sheetNo, widthPx, elements.map(toDto)),
    placeholderData: keepPreviousData,
    gcTime: 0,
  })

/** The current canvas checked against every row. */
export const preflightQuery = (
  wristbandId: string,
  elements: ReadonlyArray<CanvasElement>
) =>
  queryOptions({
    queryKey: ["preflight", wristbandId, elements],
    queryFn: () => commands.checkLayout(wristbandId, elements.map(toDto)),
    // Checked again on every open: the data may have changed.
    gcTime: 0,
  })
