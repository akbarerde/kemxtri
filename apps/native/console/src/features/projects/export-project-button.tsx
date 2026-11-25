import { IconFileExport } from "@tabler/icons-react"
import { toast } from "sonner"
import { Button } from "@workspace/ui/components/button"
import { Spinner } from "@workspace/ui/components/spinner"

import { useExportProject } from "./project-file"
import type { ProjectDto } from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { fileSafeName, pickProjectSavePath } from "@/lib/ipc/files"
import { translate, useT } from "@/lib/i18n"

/** Saves the project, with everything needed to reprint it, to a file. */
export function ExportProjectButton({ project }: { project: ProjectDto }) {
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
    <Button
      variant="outline"
      onClick={() => void start()}
      disabled={exportProject.isPending}
    >
      {exportProject.isPending ? (
        <Spinner data-icon="inline-start" />
      ) : (
        <IconFileExport data-icon="inline-start" />
      )}
      {t("common.exportEllipsis")}
    </Button>
  )
}
