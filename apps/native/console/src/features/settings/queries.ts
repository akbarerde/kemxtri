import { queryOptions, useQueryClient } from "@tanstack/react-query"

import { api, useWriteMutation } from "@workspace/api-client"
import type { BackupInfoDto, BackupSummaryDto } from "@workspace/api-client"

/** The data and backup folders and the newest backup. */
export type BackupInfo = BackupInfoDto

/** What a backup file holds, read before restoring it. */
export type BackupSummary = BackupSummaryDto

export const backupInfoQuery = queryOptions({
  queryKey: ["backup-info"],
  queryFn: () => api.backupInfo(),
})

/** Writes a backup of all data to a `.zip` path. */
export function useBackupNow() {
  const queryClient = useQueryClient()
  return useWriteMutation({
    mutationFn: (path: string) => api.backupNow(path),
    onSuccess: () =>
      queryClient.invalidateQueries({ queryKey: backupInfoQuery.queryKey }),
  })
}

/** Checks that a file is a backup this version can restore. */
export function useInspectBackup() {
  return useWriteMutation({
    mutationFn: (path: string) => api.inspectBackup(path),
  })
}

/** Replaces all data with a backup (the current data is backed up first). */
export function useRestoreBackup() {
  const queryClient = useQueryClient()
  return useWriteMutation({
    mutationFn: (path: string) => api.restoreBackup(path),
    // Every page's data may have changed: drop it all and refetch.
    onSuccess: () => queryClient.resetQueries(),
  })
}
