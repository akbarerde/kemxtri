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
import { AccessBanner } from "@/features/sharing/access-banner"
import { isNotFound } from "@/lib/ipc/errors"
import { useT } from "@/lib/i18n"

export const Route = createFileRoute("/projects/$projectId")({
  loader: async ({ context, params }) => {
    try {
      await context.queryClient.ensureQueryData(projectQuery(params.projectId))
    } catch (error) {
      if (isNotFound(error)) throw notFound()
      throw error
    }
  },
  notFoundComponent: ProjectNotFound,
  component: ProjectLayout,
})

function ProjectLayout() {
  const { projectId } = Route.useParams()
  return (
    <>
      <AccessBanner projectId={projectId} />
      <Outlet />
    </>
  )
}

function ProjectNotFound() {
  const t = useT()

  return (
    <div className="flex flex-1 p-4 lg:p-6">
      <Empty className="border">
        <EmptyHeader>
          <EmptyMedia variant="icon">
            <IconFolderOff />
          </EmptyMedia>
          <EmptyTitle>{t("projects.notFound")}</EmptyTitle>
          <EmptyDescription>
            {t("projects.notFoundDescription")}
          </EmptyDescription>
        </EmptyHeader>
        <EmptyContent>
          <Button
            variant="outline"
            nativeButton={false}
            render={<Link to="/projects" />}
          >
            {t("projects.backToProjects")}
          </Button>
        </EmptyContent>
      </Empty>
    </div>
  )
}
