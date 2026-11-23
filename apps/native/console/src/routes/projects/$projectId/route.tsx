import { Link, Outlet, createFileRoute, notFound } from "@tanstack/react-router"
import { IconFolderOff } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@workspace/ui/components/empty"

import { projectQuery } from "@/features/projects/queries"
import { isNotFound } from "@/lib/ipc/errors"

export const Route = createFileRoute("/projects/$projectId")({
  loader: async ({ context, params }) => {
    try {
      const project = await context.queryClient.ensureQueryData(
        projectQuery(params.projectId),
      )
      return { crumb: project.name }
    } catch (error) {
      if (isNotFound(error)) throw notFound()
      throw error
    }
  },
  notFoundComponent: ProjectNotFound,
  component: Outlet,
})

function ProjectNotFound() {
  return (
    <div className="flex flex-1 p-4 lg:p-6">
      <Empty className="border">
        <EmptyHeader>
          <EmptyMedia variant="icon">
            <IconFolderOff />
          </EmptyMedia>
          <EmptyTitle>Project not found</EmptyTitle>
          <EmptyDescription>
            It may have been deleted. Its wristbands were deleted with it.
          </EmptyDescription>
        </EmptyHeader>
        <EmptyContent>
          <Button variant="outline" render={<Link to="/projects" />}>
            Back to projects
          </Button>
        </EmptyContent>
      </Empty>
    </div>
  )
}
