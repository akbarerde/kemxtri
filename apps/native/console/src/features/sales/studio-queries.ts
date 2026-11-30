import { queryOptions } from "@tanstack/react-query"

import { api } from "@workspace/api-client"

// Sales links documents to the projects and wristbands that Studio makes;
// the server's studio directory lists them.
export const studioProjectsQuery = queryOptions({
  queryKey: ["studio", "projects"],
  queryFn: () => api.listStudioProjects(),
})

/** Wristbands of one project, or of every project when omitted. */
export const studioWristbandsQuery = (projectId?: string) =>
  queryOptions({
    queryKey: ["studio", "wristbands", projectId ?? "all"],
    queryFn: () => api.listStudioWristbands(projectId ?? null),
  })
