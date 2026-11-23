import { useNavigate } from "@tanstack/react-router"
import { Button } from "@workspace/ui/components/button"
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@workspace/ui/components/dialog"

import { ProjectForm } from "./project-form"
import { useCreateProject } from "./queries"

const FORM_ID = "new-project"

interface NewProjectDialogProps {
  open: boolean
  onOpenChange: (open: boolean) => void
}

/** Creates a project and opens it. */
export function NewProjectDialog({
  open,
  onOpenChange,
}: NewProjectDialogProps) {
  const create = useCreateProject()
  const navigate = useNavigate()

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        onOpenChange(next)
        if (!next) create.reset()
      }}
    >
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>New project</DialogTitle>
          <DialogDescription>
            A project groups the wristbands of one event or client.
          </DialogDescription>
        </DialogHeader>
        <ProjectForm
          id={FORM_ID}
          defaultValues={{ name: "", description: "" }}
          serverError={create.error}
          onSubmit={(input) =>
            create.mutate(input, {
              onSuccess: (project) => {
                onOpenChange(false)
                create.reset()
                void navigate({
                  to: "/projects/$projectId",
                  params: { projectId: project.id },
                })
              },
            })
          }
        />
        <DialogFooter>
          <DialogClose render={<Button variant="outline" />}>
            Cancel
          </DialogClose>
          <Button type="submit" form={FORM_ID} disabled={create.isPending}>
            Create
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
