import { useState } from "react"
import { useNavigate } from "@tanstack/react-router"
import { IconFileImport } from "@tabler/icons-react"
import { toast } from "sonner"
import {
  AlertDialog,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@workspace/ui/components/alert-dialog"
import { Button } from "@workspace/ui/components/button"
import { Spinner } from "@workspace/ui/components/spinner"

import {
  sharedCodesWarning,
  useImportProject,
  useInspectProjectFile,
} from "./project-file"
import type { ProjectFileSummaryDto } from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { pickProjectFile } from "@/lib/ipc/files"
import { useT } from "@/lib/i18n"

/**
 * Imports a `.kemxtri` file. A project already on this PC is replaced only
 * after the user confirms; then the project opens.
 */
export function ImportProjectButton({
  size = "default",
}: {
  size?: "sm" | "default"
}) {
  const t = useT()
  const inspect = useInspectProjectFile()
  const importProject = useImportProject()
  const navigate = useNavigate()
  const [replacing, setReplacing] = useState<{
    path: string
    summary: ProjectFileSummaryDto
  } | null>(null)

  const run = (path: string, replace: boolean) => {
    importProject.mutate(
      { path, replace },
      {
        onSuccess: (result) => {
          setReplacing(null)
          toast.success(t("projects.imported"))
          if (result.sharedCodes > 0) {
            toast.warning(sharedCodesWarning(result.sharedCodes))
          }
          void navigate({
            to: "/projects/$projectId",
            params: { projectId: result.projectId },
          })
        },
        onError: (error) => toast.error(commandErrorMessage(error)),
      }
    )
  }

  const choose = async () => {
    const path = await pickProjectFile()
    if (!path) return
    inspect.mutate(path, {
      onSuccess: (summary) => {
        if (summary.exists) setReplacing({ path, summary })
        else run(path, false)
      },
      onError: (error) => toast.error(commandErrorMessage(error)),
    })
  }

  const busy = inspect.isPending || importProject.isPending
  // The project may have been renamed on this PC since the file was made.
  const fileName = replacing?.summary.name ?? ""
  const localName = replacing?.summary.existingName ?? fileName
  const renamed = localName !== fileName

  return (
    <>
      <Button
        variant="outline"
        size={size}
        onClick={() => void choose()}
        disabled={busy}
      >
        {busy && !replacing ? (
          <Spinner data-icon="inline-start" />
        ) : (
          <IconFileImport data-icon="inline-start" />
        )}
        {t("common.importEllipsis")}
      </Button>
      <AlertDialog
        open={replacing !== null}
        onOpenChange={(open) => {
          if (!open && !importProject.isPending) setReplacing(null)
        }}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>
              {t("projects.replaceTitle", { name: localName })}
            </AlertDialogTitle>
            <AlertDialogDescription>
              {renamed
                ? t("projects.replaceRenamed", { name: fileName })
                : t("projects.replaceSame")}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel disabled={importProject.isPending}>
              {t("common.cancel")}
            </AlertDialogCancel>
            <Button
              variant="destructive"
              disabled={importProject.isPending}
              onClick={() => replacing && run(replacing.path, true)}
            >
              {importProject.isPending && <Spinner data-icon="inline-start" />}
              {importProject.isPending
                ? t("projects.replacing")
                : t("projects.replace")}
            </Button>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  )
}
