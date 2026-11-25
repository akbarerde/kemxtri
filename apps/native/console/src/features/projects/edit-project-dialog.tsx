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
import { useT } from "@/lib/i18n"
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
  const t = useT()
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
          <DialogTitle>{t("projects.editTitle")}</DialogTitle>
          <DialogDescription>
            {t("projects.dialogDescription")}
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
                  toast.success(t("common.saved"))
                },
              }
            )
          }
        />
        <DialogFooter>
          <DialogClose render={<Button variant="outline" />}>
            {t("common.cancel")}
          </DialogClose>
          <Button type="submit" form={FORM_ID} disabled={update.isPending}>
            {update.isPending && <Spinner data-icon="inline-start" />}
            {t("common.save")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
