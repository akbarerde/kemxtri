import { useNavigate } from "@tanstack/react-router"
import { toast } from "sonner"
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@workspace/ui/components/alert-dialog"

import { deleteQuestion } from "./delete-question"
import { useDeleteProject } from "./queries"
import type { ProjectDto } from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { translate, useT } from "@/lib/i18n"

/** Deletes the project (and its wristbands) after confirmation. */
export function DeleteProjectDialog({
  project,
  open,
  onOpenChange,
}: {
  project: ProjectDto
  open: boolean
  onOpenChange: (open: boolean) => void
}) {
  const remove = useDeleteProject()
  const navigate = useNavigate()
  const t = useT()

  return (
    <AlertDialog open={open} onOpenChange={onOpenChange}>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>{t("projects.deleteOne")}</AlertDialogTitle>
          <AlertDialogDescription>
            {deleteQuestion([project], t)}
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>{t("common.cancel")}</AlertDialogCancel>
          <AlertDialogAction
            variant="destructive"
            disabled={remove.isPending}
            onClick={() =>
              remove.mutate(project.id, {
                onSuccess: () => {
                  toast.success(
                    translate("projects.deletedOne", { name: project.name })
                  )
                  void navigate({ to: "/projects" })
                },
                onError: (error) => toast.error(commandErrorMessage(error)),
              })
            }
          >
            {t("common.delete")}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}
