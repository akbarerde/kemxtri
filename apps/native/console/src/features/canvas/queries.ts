import {
  keepPreviousData,
  queryOptions,
  useMutation,
  useQueryClient,
} from "@tanstack/react-query"

import type { CanvasElement } from "./element"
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
      el.widthMm,
      el.kind.kind === "qr" ? el.widthMm : el.heightMm,
      value,
    ],
    queryFn: async () =>
      (await commands.elementShapes([toDto(el)], [value]))[0] ?? null,
    staleTime: Infinity,
    placeholderData: keepPreviousData,
  })

/** The elements of a standard preset for the wristband's security cut. */
export const presetElements = (
  wristbandId: string,
  preset: PresetDto,
  column: string,
  withQr: boolean
) => commands.layoutPresets(wristbandId, preset, column, withQr)

/**
 * Saves the layout. The wristband's status may change with it, and the
 * previews and checks of the saved layout go stale.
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
      for (const queryKey of [
        ["record-preview", layout.wristbandId],
        ["preflight", layout.wristbandId],
        ["wristbands"],
        ["projects"],
        ["dashboard"],
      ]) {
        void queryClient.invalidateQueries({ queryKey })
      }
    },
  })
}

/** Row `rowNo` rendered with the saved layout (`savedAtMs` keys the save). */
export const recordPreviewQuery = (
  wristbandId: string,
  rowNo: number,
  widthPx: number,
  savedAtMs: number
) =>
  queryOptions({
    queryKey: ["record-preview", wristbandId, rowNo, widthPx, savedAtMs],
    queryFn: () => commands.recordPreview(wristbandId, rowNo, widthPx),
    placeholderData: keepPreviousData,
    // Rendered again on every open: the data or artwork may have changed.
    gcTime: 0,
  })

/** The saved layout checked against every row. */
export const preflightQuery = (wristbandId: string, savedAtMs: number) =>
  queryOptions({
    queryKey: ["preflight", wristbandId, savedAtMs],
    queryFn: () => commands.checkLayout(wristbandId),
    // Checked again on every open: the data may have changed.
    gcTime: 0,
  })
