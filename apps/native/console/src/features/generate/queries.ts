import { keepPreviousData, queryOptions } from "@tanstack/react-query"

import { commands } from "@/lib/ipc/bindings"

/** What Generate would write: rows, sheets, New rows only, file names. */
export const generatePlanQuery = (wristbandId: string) =>
  queryOptions({
    queryKey: ["generate-plan", wristbandId],
    queryFn: () => commands.generatePlan(wristbandId),
    // The data or the runs may have changed since the last open.
    gcTime: 0,
  })

/** Sheet `sheetNo` with the saved canvas (`savedAtMs` keys the save). */
export const sheetPreviewQuery = (
  wristbandId: string,
  sheetNo: number,
  widthPx: number,
  savedAtMs: number
) =>
  queryOptions({
    queryKey: ["sheet-preview", wristbandId, sheetNo, widthPx, savedAtMs],
    queryFn: () => commands.sheetPreview(wristbandId, sheetNo, widthPx),
    placeholderData: keepPreviousData,
    gcTime: 0,
  })
