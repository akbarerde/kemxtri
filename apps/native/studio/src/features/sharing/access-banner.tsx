import { useQuery } from "@tanstack/react-query"
import { IconEdit, IconLock } from "@tabler/icons-react"
import { Alert, AlertDescription } from "@workspace/ui/components/alert"
import { Button } from "@workspace/ui/components/button"
import { Spinner } from "@workspace/ui/components/spinner"

import { useT } from "@/lib/i18n"

import { projectAccessQuery, useDoneEditing, useEditProject } from "./queries"

/**
 * At the top of a project's pages: "Read-only — check out this project to
 * edit" with Edit while it is only a view, and the way to let go of it
 * (Done editing) while this PC holds it.
 */
export function AccessBanner({ projectId }: { projectId: string }) {
  const t = useT()
  const { data } = useQuery(projectAccessQuery(projectId))
  const edit = useEditProject()
  const done = useDoneEditing()
  if (!data) return null

  if (!data.editable) {
    return (
      <Alert
        className="mx-4 mt-4 w-auto lg:mx-6"
        data-testid="read-only-banner"
      >
        <IconLock />
        <AlertDescription className="flex items-center justify-between gap-3">
          <span>{t("sharing.readOnlyNotice")}</span>
          <Button
            size="sm"
            data-testid="edit-project"
            disabled={edit.isPending}
            onClick={() => edit.mutate(projectId)}
          >
            {edit.isPending ? <Spinner /> : <IconEdit />}
            {t("sharing.edit")}
          </Button>
        </AlertDescription>
      </Alert>
    )
  }
  return (
    <Alert className="mx-4 mt-4 w-auto lg:mx-6" data-testid="editing-banner">
      <IconEdit />
      <AlertDescription className="flex items-center justify-between gap-3">
        <span>
          {data.conflictOf
            ? t("sharing.conflictNotice")
            : t("sharing.editingNotice")}
        </span>
        <Button
          size="sm"
          variant="outline"
          data-testid="done-editing"
          disabled={done.isPending}
          onClick={() => done.mutate(projectId)}
        >
          {done.isPending && <Spinner />}
          {t("sharing.doneEditing")}
        </Button>
      </AlertDescription>
    </Alert>
  )
}
