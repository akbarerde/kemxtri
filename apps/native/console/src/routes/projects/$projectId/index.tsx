import { useState } from "react"
import { useSuspenseQuery } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"
import { IconPlus } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"

import { EditProjectDialog } from "@/features/projects/edit-project-dialog"
import { ProjectActions } from "@/features/projects/project-actions"
import { projectQuery, wristbandsQuery } from "@/features/projects/queries"
import { WristbandDialog } from "@/features/projects/wristband-dialog"
import { WristbandsTable } from "@/features/projects/wristbands-table"
import { useT } from "@/lib/i18n"

export const Route = createFileRoute("/projects/$projectId/")({
  loader: ({ context, params }) =>
    context.queryClient.ensureQueryData(wristbandsQuery(params.projectId)),
  component: ProjectPage,
})

function ProjectPage() {
  const { projectId } = Route.useParams()
  const { data: project } = useSuspenseQuery(projectQuery(projectId))
  const { data: wristbands } = useSuspenseQuery(wristbandsQuery(projectId))
  const [editing, setEditing] = useState(false)
  const [adding, setAdding] = useState(false)
  const t = useT()
  const addWristband = (size: "sm" | "default") => (
    <Button size={size} onClick={() => setAdding(true)}>
      <IconPlus data-icon="inline-start" />
      {t("projects.addWristband")}
    </Button>
  )

  return (
    <div className="flex min-w-0 flex-1 flex-col gap-5 p-4 lg:p-6">
      <header className="flex flex-wrap items-start gap-x-6 gap-y-3 border-b pb-4">
        <div className="flex min-w-0 flex-1 basis-60 flex-col gap-1">
          <h1 className="font-heading text-2xl font-semibold tracking-tight wrap-anywhere">
            {project.name}
          </h1>
          {project.description && (
            <p className="max-w-xl text-sm wrap-anywhere whitespace-pre-line text-muted-foreground">
              {project.description}
            </p>
          )}
        </div>
        <div className="ml-auto shrink-0">
          <ProjectActions project={project} onEdit={() => setEditing(true)} />
        </div>
      </header>
      <section className="flex flex-col gap-4">
        <h2 className="font-heading text-lg font-medium">
          {t("projects.wristbands")}
        </h2>
        <WristbandsTable
          rows={wristbands}
          showProject={false}
          showGenerate
          action={addWristband("sm")}
          emptyAction={addWristband("default")}
        />
      </section>
      <EditProjectDialog
        project={project}
        open={editing}
        onOpenChange={setEditing}
      />
      <WristbandDialog
        projectId={projectId}
        open={adding}
        onOpenChange={setAdding}
      />
    </div>
  )
}
