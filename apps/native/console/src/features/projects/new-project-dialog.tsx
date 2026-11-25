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
import { useT } from "@/lib/i18n"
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
  const t = useT()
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
          <DialogTitle>{t("projects.newTitle")}</DialogTitle>
          <DialogDescription>
            {t("projects.dialogDescription")}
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
            {t("common.cancel")}
          </DialogClose>
          <Button type="submit" form={FORM_ID} disabled={create.isPending}>
            {t("common.create")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
