import {
  keepPreviousData,
  queryOptions,
  useMutation,
  useQueryClient,
} from "@tanstack/react-query"

import { commands } from "@/lib/ipc/bindings"
import type {
  ColumnInput,
  DataDto_Serialize,
  EditColumnsInput,
  RowDto,
} from "@/lib/ipc/bindings"

/** A wristband's data, as the commands return it. */
export type Data = DataDto_Serialize

/** One data row. */
export type DataRow = RowDto

export const dataQuery = (wristbandId: string) =>
  queryOptions({
    queryKey: ["data", wristbandId],
    queryFn: () => commands.getData(wristbandId),
  })

export const codeClashesQuery = (wristbandId: string) =>
  queryOptions({
    queryKey: ["code-clashes", wristbandId],
    queryFn: () => commands.codeClashes(wristbandId),
    refetchInterval: 4000,
  })

/** One page (0-based) of the data rows. */
export const rowsPageQuery = (
  wristbandId: string,
  pageIndex: number,
  pageSize: number
) =>
  queryOptions({
    queryKey: ["rows", wristbandId, pageIndex, pageSize],
    queryFn: () =>
      commands.listDataRows(wristbandId, pageIndex * pageSize, pageSize),
    placeholderData: keepPreviousData,
  })

/**
 * After a data change: the data itself, its rows, the wristband (imports
 * set its quantity), project lists and the dashboard.
 */
function useOnDataChange() {
  const queryClient = useQueryClient()
  return (data: Data) => {
    queryClient.setQueryData(dataQuery(data.wristbandId).queryKey, data)
    for (const queryKey of [
      ["rows", data.wristbandId],
      ["code-clashes", data.wristbandId],
      ["preview", data.wristbandId],
      ["text-metrics", data.wristbandId],
      ["generate-plan", data.wristbandId],
      ["wristbands"],
      ["projects"],
      ["dashboard"],
      ["inventory"],
      ["inventory-stock-history"],
    ]) {
      void queryClient.invalidateQueries({ queryKey })
    }
  }
}

export function useImportData() {
  const onSuccess = useOnDataChange()
  return useMutation({
    mutationFn: ({
      wristbandId,
      path,
      hasHeader,
    }: {
      wristbandId: string
      path: string
      hasHeader: boolean
    }) => commands.importDataFile(wristbandId, path, hasHeader),
    onSuccess,
  })
}

/** Adds a file's rows after the imported data (also while locked). */
export function useAppendData() {
  const onSuccess = useOnDataChange()
  return useMutation({
    mutationFn: ({
      wristbandId,
      path,
      hasHeader,
    }: {
      wristbandId: string
      path: string
      hasHeader: boolean
    }) => commands.appendDataFile(wristbandId, path, hasHeader),
    onSuccess,
  })
}

export function useCreateData() {
  const onSuccess = useOnDataChange()
  return useMutation({
    mutationFn: ({
      wristbandId,
      columns,
      edit,
    }: {
      wristbandId: string
      columns: Array<ColumnInput>
      edit: EditColumnsInput | null
    }) => commands.createData(wristbandId, columns, edit),
    onSuccess,
  })
}

export function useUnlockData() {
  const onSuccess = useOnDataChange()
  return useMutation({
    mutationFn: (wristbandId: string) => commands.unlockData(wristbandId),
    onSuccess,
  })
}

export function useLockData() {
  const onSuccess = useOnDataChange()
  return useMutation({
    mutationFn: (wristbandId: string) => commands.lockData(wristbandId),
    onSuccess,
  })
}
