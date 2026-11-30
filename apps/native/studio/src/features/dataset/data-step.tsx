import { useEffect, useRef, useState } from "react"
import { useQuery, useSuspenseQuery } from "@tanstack/react-query"
import {
  IconFileSpreadsheet,
  IconTablePlus,
  IconUpload,
} from "@tabler/icons-react"
import { toast } from "sonner"
import {
  Alert,
  AlertDescription,
  AlertTitle,
} from "@workspace/ui/components/alert"
import { Button } from "@workspace/ui/components/button"
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@workspace/ui/components/empty"
import { cn } from "@workspace/ui/lib/utils"

import { CreateDataDialog } from "./create-data-dialog"
import { DataTableView } from "./data-table-view"
import { ImportDataDialog } from "./import-data-dialog"
import type { ImportMode } from "./import-data-dialog"
import { LockBanner } from "./lock-banner"
import { codeClashesQuery, dataQuery } from "./queries"
import { projectQuery, wristbandQuery } from "@/features/projects/queries"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { DATA_EXTENSIONS, onFileDrop, pickDataFile } from "@/lib/ipc/files"
import { useT } from "@/lib/i18n"

type OpenDialog =
  | { kind: "import"; path: string; mode: ImportMode }
  | { kind: "create" }
  | { kind: "edit" }
  | null

/** The Data tab: import an XLSX/CSV file or create the data, then browse it. */
export function DataStep({ wristbandId }: { wristbandId: string }) {
  const { data: wristband } = useSuspenseQuery(wristbandQuery(wristbandId))
  const { data: project } = useSuspenseQuery(projectQuery(wristband.projectId))
  const { data } = useSuspenseQuery(dataQuery(wristbandId))
  const { data: clashes = [] } = useQuery(codeClashesQuery(wristbandId))
  const [dialog, setDialog] = useState<OpenDialog>(null)
  const [hover, setHover] = useState(false)
  const t = useT()
  const locked = data.locked
  // Imported data grows from a file (also while locked); other data is
  // replaced by one.
  const imported = data.source === "imported"
  const dropMode: ImportMode = imported ? "add" : "replace"

  // One listener for the page; it reads the latest state through a ref.
  const canDrop = useRef<ImportMode | null>(null)
  canDrop.current = dialog === null && (imported || !locked) ? dropMode : null
  useEffect(() => {
    let stop: (() => void) | undefined
    let disposed = false
    onFileDrop(DATA_EXTENSIONS, {
      onHover: (over) => setHover(over && canDrop.current !== null),
      onDrop: (path) => {
        const mode = canDrop.current
        if (mode) setDialog({ kind: "import", path, mode })
      },
    })
      .then((unlisten) => {
        if (disposed) unlisten()
        else stop = unlisten
      })
      .catch((error: unknown) => toast.error(commandErrorMessage(error)))
    return () => {
      disposed = true
      stop?.()
    }
  }, [])

  const chooseFile = (mode: ImportMode) => {
    pickDataFile()
      .then((path) => {
        if (path) setDialog({ kind: "import", path, mode })
      })
      .catch((error: unknown) => toast.error(commandErrorMessage(error)))
  }

  return (
    <div className="flex flex-col gap-6">
      {clashes.length > 0 && (
        <Alert variant="destructive">
          <AlertTitle>{t("data.codeClashTitle")}</AlertTitle>
          <AlertDescription>
            <p>{t("data.codeClashDescription")}</p>
            <ul className="max-h-40 overflow-y-auto font-mono break-all">
              {clashes.map((code) => (
                <li key={code}>{code}</li>
              ))}
            </ul>
          </AlertDescription>
        </Alert>
      )}
      {locked && <LockBanner wristband={wristband} />}
      {data.source === null ? (
        <Empty
          className={cn(
            "border border-dashed transition-colors",
            hover && "border-primary bg-primary/5"
          )}
        >
          <EmptyHeader>
            <EmptyMedia variant="icon">
              {hover ? <IconUpload /> : <IconFileSpreadsheet />}
            </EmptyMedia>
            <EmptyTitle>
              {hover ? t("data.dropToImport") : t("data.dropHere")}
            </EmptyTitle>
            <EmptyDescription>{t("data.emptyDescription")}</EmptyDescription>
          </EmptyHeader>
          <EmptyContent className="flex-row justify-center">
            <Button variant="outline" onClick={() => chooseFile("replace")}>
              <IconFileSpreadsheet data-icon="inline-start" />
              {t("data.chooseFile")}
            </Button>
            <Button onClick={() => setDialog({ kind: "create" })}>
              <IconTablePlus data-icon="inline-start" />
              {t("data.createData")}
            </Button>
          </EmptyContent>
        </Empty>
      ) : (
        <div
          className={cn(
            "rounded-lg transition-shadow",
            hover && "ring-2 ring-primary ring-offset-4 ring-offset-background"
          )}
        >
          <DataTableView
            key={data.columns.map((c) => c.name).join("\n")}
            project={project}
            wristband={wristband}
            data={data}
            onAddRows={imported ? () => chooseFile("add") : undefined}
            onEdit={
              data.source === "created" && !locked
                ? () => setDialog({ kind: "edit" })
                : undefined
            }
            onImport={locked ? undefined : () => chooseFile("replace")}
          />
        </div>
      )}
      {dialog?.kind === "import" && (
        <ImportDataDialog
          wristband={wristband}
          data={data}
          path={dialog.path}
          mode={dialog.mode}
          onClose={() => setDialog(null)}
        />
      )}
      {(dialog?.kind === "create" || dialog?.kind === "edit") && (
        <CreateDataDialog
          wristband={wristband}
          data={data}
          mode={dialog.kind}
          onClose={() => setDialog(null)}
        />
      )}
    </div>
  )
}
