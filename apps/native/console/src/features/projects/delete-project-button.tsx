import { useNavigate } from "@tanstack/react-router"
import { IconTrash } from "@tabler/icons-react"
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
  AlertDialogTrigger,
} from "@workspace/ui/components/alert-dialog"
import { Button } from "@workspace/ui/components/button"

import { deleteQuestion } from "./delete-question"
import { useDeleteProject } from "./queries"
import type { ProjectDto } from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { translate, useT } from "@/lib/i18n"

/** Deletes the project (and its wristbands) after confirmation. */
export function DeleteProjectButton({ project }: { project: ProjectDto }) {
  const remove = useDeleteProject()
  const navigate = useNavigate()
  const t = useT()

  return (
    <AlertDialog>
      <AlertDialogTrigger render={<Button variant="destructive" />}>
        <IconTrash data-icon="inline-start" />
        {t("common.delete")}
      </AlertDialogTrigger>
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
