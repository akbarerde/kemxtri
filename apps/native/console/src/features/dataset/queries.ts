import {
  keepPreviousData,
  queryOptions,
  useMutation,
  useQueryClient,
} from "@tanstack/react-query"

import { commands } from "@/lib/ipc/bindings"
import type {
  DatasetDto_Serialize,
  NumberFormatDto,
  QrFormatDto,
  RecordRowDto_Serialize,
} from "@/lib/ipc/bindings"

/** A wristband's dataset, as the commands return it. */
export type Dataset = DatasetDto_Serialize

/** One row of the code list. */
export type RecordRow = RecordRowDto_Serialize

export const datasetQuery = (wristbandId: string) =>
  queryOptions({
    queryKey: ["dataset", wristbandId],
    queryFn: () => commands.getDataset(wristbandId),
  })

/** One page (0-based) of the code list. */
export const recordsPageQuery = (
  wristbandId: string,
  pageIndex: number,
  pageSize: number
) =>
  queryOptions({
    queryKey: ["records", wristbandId, pageIndex, pageSize],
    queryFn: () =>
      commands.listRecords(wristbandId, pageIndex * pageSize, pageSize),
    placeholderData: keepPreviousData,
  })

/**
 * After a dataset change: the dataset itself, its records, the wristband
 * (imports set its quantity), project lists and the preview.
 */
function useOnDatasetChange() {
  const queryClient = useQueryClient()
  return (dataset: Dataset) => {
    queryClient.setQueryData(
      datasetQuery(dataset.wristbandId).queryKey,
      dataset
    )
    for (const queryKey of [
      ["records", dataset.wristbandId],
      ["preview", dataset.wristbandId],
      ["wristbands"],
      ["projects"],
      ["dashboard"],
    ]) {
      void queryClient.invalidateQueries({ queryKey })
    }
  }
}

export function useGenerateQrCodes() {
  const onSuccess = useOnDatasetChange()
  return useMutation({
    mutationFn: ({
      wristbandId,
      format,
    }: {
      wristbandId: string
      format: QrFormatDto
    }) => commands.generateQrCodes(wristbandId, format),
    onSuccess,
  })
}

export function useSetNumberFormat() {
  const onSuccess = useOnDatasetChange()
  return useMutation({
    mutationFn: ({
      wristbandId,
      format,
    }: {
      wristbandId: string
      format: NumberFormatDto
    }) => commands.setNumberFormat(wristbandId, format),
    onSuccess,
  })
}

/** Codes from a file column or typed text, replacing or added. */
export type CodeSource =
  | { kind: "file"; path: string; column: number; hasHeader: boolean }
  | { kind: "typed"; text: string }

export function checkCodes(
  wristbandId: string,
  source: CodeSource,
  append: boolean
) {
  return source.kind === "file"
    ? commands.checkCodeFile(
        wristbandId,
        source.path,
        source.column,
        source.hasHeader,
        append
      )
    : commands.checkTypedCodes(wristbandId, source.text, append)
}

export function usePutCodes() {
  const onSuccess = useOnDatasetChange()
  return useMutation({
    mutationFn: ({
      wristbandId,
      source,
      append,
    }: {
      wristbandId: string
      source: CodeSource
      append: boolean
    }) =>
      source.kind === "file"
        ? commands.putCodeFile(
            wristbandId,
            source.path,
            source.column,
            source.hasHeader,
            append
          )
        : commands.putTypedCodes(wristbandId, source.text, append),
    onSuccess,
  })
}

export function useUnlockDataset() {
  const onSuccess = useOnDatasetChange()
  return useMutation({
    mutationFn: (wristbandId: string) => commands.unlockDataset(wristbandId),
    onSuccess,
  })
}
