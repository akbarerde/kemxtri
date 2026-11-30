import {
  queryOptions,
  useMutation,
  useQueryClient,
} from "@tanstack/react-query"

import { commands } from "@/lib/ipc/bindings"
import type {
  BackupInfoDto_Serialize,
  BackupSummaryDto,
} from "@/lib/ipc/bindings"

/** The data and backup folders and the newest backup. */
export type BackupInfo = BackupInfoDto_Serialize

/** What a backup file holds, read before restoring it. */
export type BackupSummary = BackupSummaryDto

export const backupInfoQuery = queryOptions({
  queryKey: ["backup-info"],
  queryFn: () => commands.backupInfo(),
})

/** Writes a backup of all data to a `.zip` path. */
export function useBackupNow() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (path: string) => commands.backupNow(path),
    onSuccess: () =>
      queryClient.invalidateQueries({ queryKey: backupInfoQuery.queryKey }),
  })
}

/** Checks that a file is a backup this version can restore. */
export function useInspectBackup() {
  return useMutation({
    mutationFn: (path: string) => commands.inspectBackup(path),
  })
}

/** Replaces all data with a backup (the current data is backed up first). */
export function useRestoreBackup() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (path: string) => commands.restoreBackup(path),
    // Every page's data may have changed: drop it all and refetch.
    onSuccess: () => queryClient.resetQueries(),
  })
}
