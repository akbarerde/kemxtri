import { toast } from "sonner"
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
import { Spinner } from "@workspace/ui/components/spinner"

import { ProjectForm } from "./project-form"
import { useUpdateProject } from "./queries"
import type { ProjectDto } from "@/lib/ipc/bindings"

const FORM_ID = "edit-project"

interface EditProjectDialogProps {
  project: ProjectDto
  open: boolean
  onOpenChange: (open: boolean) => void
}

/** Renames a project or changes its description. */
export function EditProjectDialog({
  project,
  open,
  onOpenChange,
}: EditProjectDialogProps) {
  const update = useUpdateProject()

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        onOpenChange(next)
        if (!next) update.reset()
      }}
    >
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>Edit project</DialogTitle>
          <DialogDescription>
            A project groups the wristbands of one event or client.
          </DialogDescription>
        </DialogHeader>
        <ProjectForm
          id={FORM_ID}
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
                  onOpenChange(false)
                  update.reset()
                  toast.success("Saved")
                },
              }
            )
          }
        />
        <DialogFooter>
          <DialogClose render={<Button variant="outline" />}>
            Cancel
          </DialogClose>
          <Button type="submit" form={FORM_ID} disabled={update.isPending}>
            {update.isPending && <Spinner data-icon="inline-start" />}
            Save
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
