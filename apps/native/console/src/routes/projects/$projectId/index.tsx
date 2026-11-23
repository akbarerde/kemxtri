import { useState } from "react"
import { useSuspenseQuery } from "@tanstack/react-query"
import { createFileRoute, useRouter } from "@tanstack/react-router"
import { IconPencil } from "@tabler/icons-react"
import { toast } from "sonner"
import { Button } from "@workspace/ui/components/button"

import { DeleteProjectButton } from "@/features/projects/delete-project-button"
import { ProjectForm } from "@/features/projects/project-form"
import { projectQuery, useUpdateProject } from "@/features/projects/queries"

export const Route = createFileRoute("/projects/$projectId/")({
  component: ProjectPage,
})

const EDIT_FORM_ID = "edit-project"

function ProjectPage() {
  const { projectId } = Route.useParams()
  const { data: project } = useSuspenseQuery(projectQuery(projectId))
  const update = useUpdateProject()
  const router = useRouter()
  const [editing, setEditing] = useState(false)

  return (
    <div className="flex flex-1 flex-col gap-6 p-4 lg:p-6">
      {editing ? (
        <section className="flex max-w-lg flex-col gap-4">
          <h1 className="font-heading text-2xl font-semibold tracking-tight">
            Edit project
          </h1>
          <ProjectForm
            id={EDIT_FORM_ID}
            defaultValues={{
              name: project.name,
              description: project.description,
            }}
            serverError={update.error}
            onSubmit={(input) =>
              update.mutate(
                { id: project.id, input },
                {
                  onSuccess: () => {
                    setEditing(false)
                    update.reset()
                    toast.success("Saved")
                    // Re-run loaders so the breadcrumb shows the new name.
                    void router.invalidate()
                  },
                },
              )
            }
          />
          <div className="flex gap-2">
            <Button
              type="submit"
              form={EDIT_FORM_ID}
              disabled={update.isPending}
            >
              Save
            </Button>
            <Button
              variant="outline"
              onClick={() => {
                setEditing(false)
                update.reset()
              }}
            >
              Cancel
            </Button>
          </div>
        </section>
      ) : (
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
              Edit
            </Button>
            <DeleteProjectButton project={project} />
          </div>
        </header>
      )}
    </div>
  )
}
