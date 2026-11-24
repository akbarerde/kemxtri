import { useMutation, useQueryClient } from "@tanstack/react-query"

import { commands } from "@/lib/ipc/bindings"

/** Writes a project to a `.kemxtri` file. */
export function useExportProject() {
  return useMutation({
    mutationFn: ({ projectId, path }: { projectId: string; path: string }) =>
      commands.exportProject(projectId, path),
  })
}

/** Checks a project file and says what it holds. */
export function useInspectProjectFile() {
  return useMutation({
    mutationFn: (path: string) => commands.inspectProjectFile(path),
  })
}

/** Imports a project file, replacing the same project only when asked. */
export function useImportProject() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: ({ path, replace }: { path: string; replace: boolean }) =>
      commands.importProject(path, replace),
    // A replaced project changes every page that shows it: drop it all.
    onSuccess: () => queryClient.resetQueries(),
  })
}

/** "{n} codes … are also used by another project on this PC." */
export function sharedCodesWarning(count: number): string {
  return count === 1
    ? "1 code in this project is also used by another project on this PC."
    : `${count} codes in this project are also used by another project on this PC.`
}
