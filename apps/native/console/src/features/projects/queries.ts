import {
  queryOptions,
  useMutation,
  useQueryClient,
} from "@tanstack/react-query"

import { commands } from "@/lib/ipc/bindings"
import type { ProjectInput, WristbandInput } from "@/lib/ipc/bindings"

// Hierarchical keys: invalidating ["projects"] also covers
// ["projects", "recent"] and ["projects", id].
export const projectsQuery = queryOptions({
  queryKey: ["projects"],
  queryFn: () => commands.listProjects(),
})

export const recentProjectsQuery = queryOptions({
  queryKey: ["projects", "recent"],
  queryFn: () => commands.recentProjects(),
})

export const projectQuery = (id: string) =>
  queryOptions({
    queryKey: ["projects", id],
    queryFn: () => commands.getProject(id),
  })

/** Wristbands of one project, or of every project when omitted. */
export const wristbandsQuery = (projectId?: string) =>
  queryOptions({
    queryKey: ["wristbands", projectId ?? "all"],
    queryFn: () => commands.listWristbands(projectId ?? null),
  })

export const wristbandQuery = (id: string) =>
  queryOptions({
    queryKey: ["wristbands", "one", id],
    queryFn: () => commands.getWristband(id),
  })

export const categoriesQuery = queryOptions({
  queryKey: ["categories"],
  queryFn: () => commands.listCategories(),
})

/** Every key a project or wristband change can affect. */
const AFFECTED_KEYS = [
  ["projects"],
  ["wristbands"],
  ["categories"],
  ["dashboard"],
]

function useInvalidateAffected() {
  const queryClient = useQueryClient()
  return () => {
    // Not awaited: callers navigate right away, and refetching a page that
    // is about to unmount must not hold the mutation open.
    for (const queryKey of AFFECTED_KEYS) {
      void queryClient.invalidateQueries({ queryKey })
    }
  }
}

export function useCreateProject() {
  const onSuccess = useInvalidateAffected()
  return useMutation({
    mutationFn: (input: ProjectInput) => commands.createProject(input),
    onSuccess,
  })
}

export function useUpdateProject() {
  const queryClient = useQueryClient()
  const invalidate = useInvalidateAffected()
  return useMutation({
    mutationFn: ({ id, input }: { id: string; input: ProjectInput }) =>
      commands.updateProject(id, input),
    onSuccess: (project) => {
      // Seed the detail so route loaders (breadcrumbs) read the new name.
      queryClient.setQueryData(projectQuery(project.id).queryKey, project)
      invalidate()
    },
  })
}

export function useDeleteProject() {
  const onSuccess = useInvalidateAffected()
  return useMutation({
    mutationFn: (id: string) => commands.deleteProject(id),
    onSuccess,
  })
}

export function useAddWristband() {
  const onSuccess = useInvalidateAffected()
  return useMutation({
    mutationFn: ({
      projectId,
      input,
    }: {
      projectId: string
      input: WristbandInput
    }) => commands.addWristband(projectId, input),
    onSuccess,
  })
}

export function useUpdateWristband() {
  const queryClient = useQueryClient()
  const invalidate = useInvalidateAffected()
  return useMutation({
    mutationFn: ({ id, input }: { id: string; input: WristbandInput }) =>
      commands.updateWristband(id, input),
    onSuccess: (wristband) => {
      queryClient.setQueryData(wristbandQuery(wristband.id).queryKey, wristband)
      invalidate()
    },
  })
}

export function useDeleteWristband() {
  const onSuccess = useInvalidateAffected()
  return useMutation({
    mutationFn: (id: string) => commands.deleteWristband(id),
    onSuccess,
  })
}
