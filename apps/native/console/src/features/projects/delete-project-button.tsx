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

import { useDeleteProject } from "./queries"
import type { ProjectDto } from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"

function deleteQuestion({ name, wristbandCount }: ProjectDto): string {
  if (wristbandCount === 0) return `Delete “${name}”? This cannot be undone.`
  const noun = wristbandCount === 1 ? "wristband" : "wristbands"
  return `Delete “${name}” and its ${wristbandCount} ${noun}? This cannot be undone.`
}

/** Deletes the project (and its wristbands) after confirmation. */
export function DeleteProjectButton({ project }: { project: ProjectDto }) {
  const remove = useDeleteProject()
  const navigate = useNavigate()

  return (
    <AlertDialog>
      <AlertDialogTrigger render={<Button variant="destructive" />}>
        <IconTrash data-icon="inline-start" />
        Delete
      </AlertDialogTrigger>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>Delete project</AlertDialogTitle>
          <AlertDialogDescription>
            {deleteQuestion(project)}
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>Cancel</AlertDialogCancel>
          <AlertDialogAction
            variant="destructive"
            disabled={remove.isPending}
            onClick={() =>
              remove.mutate(project.id, {
                onSuccess: () => {
                  toast.success(`Project “${project.name}” deleted`)
                  void navigate({ to: "/projects" })
                },
                onError: (error) => toast.error(commandErrorMessage(error)),
              })
            }
          >
            Delete
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}
