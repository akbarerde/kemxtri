import { useState } from "react"
import { useSuspenseQuery } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"
import { IconPencil, IconPlus } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"

import { DeleteProjectButton } from "@/features/projects/delete-project-button"
import { EditProjectDialog } from "@/features/projects/edit-project-dialog"
import { ExportProjectButton } from "@/features/projects/export-project-button"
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
    <div className="flex flex-1 flex-col gap-6 p-4 lg:p-6">
      <header className="flex flex-wrap items-start justify-between gap-4">
        <div className="flex max-w-2xl flex-col gap-1">
          <h1 className="font-heading text-2xl font-semibold tracking-tight">
            {project.name}
          </h1>
          {project.description && (
            <p className="text-sm whitespace-pre-line text-muted-foreground">
              {project.description}
            </p>
          )}
        </div>
        <div className="flex gap-2">
          <Button variant="outline" onClick={() => setEditing(true)}>
            <IconPencil data-icon="inline-start" />
            {t("common.edit")}
          </Button>
          <ExportProjectButton project={project} />
          <DeleteProjectButton project={project} />
        </div>
      </header>
      <section className="flex flex-col gap-4">
        <h2 className="font-heading text-lg font-medium">
          {t("projects.wristbands")}
        </h2>
        <WristbandsTable
          rows={wristbands}
          showProject={false}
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
