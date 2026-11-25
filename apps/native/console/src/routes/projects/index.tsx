import { useState } from "react"
import { useSuspenseQuery } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"
import { IconFolder, IconPlus } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@workspace/ui/components/empty"

import { ImportProjectButton } from "@/features/projects/import-project-button"
import { NewProjectDialog } from "@/features/projects/new-project-dialog"
import { ProjectsTable } from "@/features/projects/projects-table"
import { projectsQuery } from "@/features/projects/queries"
import { useT } from "@/lib/i18n"

export const Route = createFileRoute("/projects/")({
  loader: ({ context }) => context.queryClient.ensureQueryData(projectsQuery),
  component: ProjectsPage,
})

function ProjectsPage() {
  const { data: projects } = useSuspenseQuery(projectsQuery)
  const [creating, setCreating] = useState(false)
  const t = useT()

  return (
    <div className="flex flex-1 flex-col gap-6 p-4 lg:p-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div className="flex flex-col gap-1">
          <h1 className="font-heading text-2xl font-semibold tracking-tight">
            {t("projects.title")}
          </h1>
          <p className="text-sm text-muted-foreground">
            {t("projects.description")}
          </p>
        </div>
        <ImportProjectButton />
      </div>
      {projects.length > 0 ? (
        <ProjectsTable
          rows={projects}
          action={
            <Button size="sm" onClick={() => setCreating(true)}>
              <IconPlus data-icon="inline-start" />
              {t("projects.new")}
            </Button>
          }
        />
      ) : (
        <Empty className="border">
          <EmptyHeader>
            <EmptyMedia variant="icon">
              <IconFolder />
            </EmptyMedia>
            <EmptyTitle>{t("projects.emptyTitle")}</EmptyTitle>
            <EmptyDescription>
              {t("projects.emptyDescription")}
            </EmptyDescription>
          </EmptyHeader>
          <EmptyContent>
            <Button onClick={() => setCreating(true)}>
              <IconPlus data-icon="inline-start" />
              {t("projects.new")}
            </Button>
          </EmptyContent>
        </Empty>
      )}
      <NewProjectDialog open={creating} onOpenChange={setCreating} />
    </div>
  )
}
