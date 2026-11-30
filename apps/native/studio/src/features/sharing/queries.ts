import {
  queryOptions,
  useMutation,
  useQueryClient,
} from "@tanstack/react-query"
import { toast } from "sonner"

import { commands } from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { translate } from "@/lib/i18n"

/** Every project of the server and of this PC, with who holds each. */
export const sharedProjectsQuery = queryOptions({
  queryKey: ["shared-projects"],
  queryFn: () => commands.sharedProjects(),
  refetchInterval: 15_000,
})

/** Whether a project may be edited on this PC. */
export const projectAccessQuery = (projectId: string) =>
  queryOptions({
    queryKey: ["project-access", projectId],
    queryFn: () => commands.projectAccess(projectId),
    refetchInterval: 10_000,
  })

/** A project's content or state changed: everything that shows it reloads. */
function useRefreshAll() {
  const queryClient = useQueryClient()
  return () => queryClient.invalidateQueries()
}

export function useOpenShared() {
  const refresh = useRefreshAll()
  return useMutation({
    mutationFn: (projectId: string) => commands.openSharedProject(projectId),
    onSuccess: () => void refresh(),
    onError: (error) => toast.error(commandErrorMessage(error)),
  })
}

export function useEditProject() {
  const refresh = useRefreshAll()
  return useMutation({
    mutationFn: (projectId: string) => commands.editProject(projectId),
    onSuccess: () => {
      toast.success(translate("sharing.checkoutDone"))
      void refresh()
    },
    onError: (error) => toast.error(commandErrorMessage(error)),
  })
}

export function useDoneEditing() {
  const refresh = useRefreshAll()
  return useMutation({
    mutationFn: (projectId: string) => commands.doneEditing(projectId),
    onSuccess: (done) => {
      if (done.conflictCopyName) {
        toast.warning(
          translate("sharing.conflictCopyMade", { name: done.conflictCopyName })
        )
      } else {
        toast.success(
          translate("sharing.doneEditingDone", { version: done.version })
        )
      }
      void refresh()
    },
    onError: (error) => toast.error(commandErrorMessage(error)),
  })
}
