import { useState } from "react"
import {
  IconDotsVertical,
  IconFileExport,
  IconPencil,
  IconTrash,
} from "@tabler/icons-react"
import { toast } from "sonner"
import { Button } from "@workspace/ui/components/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@workspace/ui/components/dropdown-menu"

import { DeleteProjectDialog } from "./delete-project-dialog"
import { useExportProject } from "./project-file"
import type { ProjectDto } from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { fileSafeName, pickProjectSavePath } from "@/lib/ipc/files"
import { translate, useT } from "@/lib/i18n"

export function ProjectActions({
  project,
  onEdit,
}: {
  project: ProjectDto
  onEdit: () => void
}) {
  const [deleting, setDeleting] = useState(false)
  const exportProject = useExportProject()
  const t = useT()

  const start = async () => {
    const path = await pickProjectSavePath(
      `${fileSafeName(project.name, "Project")}.kemxtri`
    )
    if (!path) return
    exportProject.mutate(
      { projectId: project.id, path },
      {
        onSuccess: (file) =>
          toast.success(translate("projects.exported"), {
            description: file.path,
          }),
        onError: (error) => toast.error(commandErrorMessage(error)),
      }
    )
  }

  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger
          render={<Button variant="outline" size="icon" />}
          aria-label={t("common.actionsFor", { name: project.name })}
        >
          <IconDotsVertical aria-hidden />
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">
          <DropdownMenuGroup>
            <DropdownMenuItem onClick={onEdit}>
              <IconPencil aria-hidden />
              {t("common.editEllipsis")}
            </DropdownMenuItem>
            <DropdownMenuItem
              onClick={() =>
                void start().catch((error: unknown) =>
                  toast.error(commandErrorMessage(error))
                )
              }
              disabled={exportProject.isPending}
            >
              <IconFileExport aria-hidden />
              {t("common.exportEllipsis")}
            </DropdownMenuItem>
            <DropdownMenuItem
              variant="destructive"
              onClick={() => setDeleting(true)}
            >
              <IconTrash aria-hidden />
              {t("common.delete")}
            </DropdownMenuItem>
          </DropdownMenuGroup>
        </DropdownMenuContent>
      </DropdownMenu>
      <DeleteProjectDialog
        project={project}
        open={deleting}
        onOpenChange={setDeleting}
      />
    </>
  )
}
