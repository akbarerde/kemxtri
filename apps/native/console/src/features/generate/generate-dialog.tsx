import { useState } from "react"
import { useQuery, useQueryClient } from "@tanstack/react-query"
import {
  IconAlertTriangle,
  IconCircleCheck,
  IconFolder,
  IconPrinter,
} from "@tabler/icons-react"
import { toast } from "sonner"
import {
  Alert,
  AlertDescription,
  AlertTitle,
} from "@workspace/ui/components/alert"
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
import { Button } from "@workspace/ui/components/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@workspace/ui/components/dialog"
import {
  Field,
  FieldContent,
  FieldDescription,
  FieldError,
  FieldLabel,
  FieldLegend,
  FieldSet,
} from "@workspace/ui/components/field"
import { Input } from "@workspace/ui/components/input"
import { Progress } from "@workspace/ui/components/progress"
import {
  RadioGroup,
  RadioGroupItem,
} from "@workspace/ui/components/radio-group"
import { Spinner } from "@workspace/ui/components/spinner"

import { generatePlanQuery } from "./queries"
import { formatCount } from "@/lib/format"
import { commands } from "@/lib/ipc/bindings"
import type {
  GeneratePlanDto,
  GenerateProgressDto,
  GenerateResultDto,
  ScopeDto,
  SheetRangeDto,
} from "@/lib/ipc/bindings"
import { commandErrorMessage, fieldError } from "@/lib/ipc/errors"
import { pickFolder } from "@/lib/ipc/files"
import { generateWithProgress } from "@/lib/ipc/generate"

/** The last folder used, remembered on this PC. */
const FOLDER_KEY = "kemxtri.generate.folder"

const readFolder = (): string | null => {
  try {
    return localStorage.getItem(FOLDER_KEY)
  } catch {
    return null
  }
}

const rememberFolder = (folder: string) => {
  try {
    localStorage.setItem(FOLDER_KEY, folder)
  } catch {
    // Remembering the folder is a convenience only.
  }
}

const baseName = (path: string) => path.split(/[\\/]/).pop() ?? path

/** The file names a scope writes (a reprint writes the PDF only). */
function fileNames(
  plan: GeneratePlanDto,
  scope: ScopeDto,
  sheets: SheetRangeDto | null
) {
  if (scope === "reprint") {
    if (!sheets) return null
    const range =
      sheets.first === sheets.last
        ? ` sheet ${sheets.first}`
        : ` sheets ${sheets.first}-${sheets.last}`
    return { pdf: `${plan.fileBase}${range}.pdf`, data: null }
  }
  const range =
    scope === "newRows" && plan.newRows
      ? ` rows ${plan.newRows.firstRow}-${plan.newRows.lastRow}`
      : ""
  const base = `${plan.fileBase}${range}`
  return { pdf: `${base}.pdf`, data: `${base}.${plan.dataExtension}` }
}

/** A whole sheet number typed into a field, or null. */
const sheetNumber = (text: string) =>
  /^\s*\d+\s*$/.test(text) ? Number(text) : null

/** The typed reprint range when it is within 1 to `printed`. */
function reprintRange(
  first: string,
  last: string,
  printed: number | null
): SheetRangeDto | null {
  const a = sheetNumber(first)
  const b = sheetNumber(last)
  if (a === null || b === null || printed === null) return null
  return a >= 1 && a <= b && b <= printed ? { first: a, last: b } : null
}

type Run =
  | { state: "idle" }
  | { state: "running"; progress: GenerateProgressDto | null }
  | { state: "done"; result: GenerateResultDto; folder: string }
  | { state: "failed"; message: string }
  | { state: "exists"; message: string }

interface GenerateDialogProps {
  wristbandId: string
  open: boolean
  onOpenChange: (open: boolean) => void
}

/** Picks the rows and a folder, then writes the PDF and the data file. */
export function GenerateDialog({
  wristbandId,
  open,
  onOpenChange,
}: GenerateDialogProps) {
  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        // A run can't be left running behind a closed dialog.
        if (!next && document.querySelector("[data-generating]")) return
        onOpenChange(next)
      }}
    >
      <DialogContent className="sm:max-w-xl">
        {open && (
          <GenerateForm
            wristbandId={wristbandId}
            onClose={() => onOpenChange(false)}
          />
        )}
      </DialogContent>
    </Dialog>
  )
}

function GenerateForm({
  wristbandId,
  onClose,
}: {
  wristbandId: string
  onClose: () => void
}) {
  const queryClient = useQueryClient()
  const plan = useQuery(generatePlanQuery(wristbandId))
  const [choice, setChoice] = useState<ScopeDto | null>(null)
  const [folder, setFolder] = useState<string | null>(readFolder)
  const [run, setRun] = useState<Run>({ state: "idle" })
  const [firstSheet, setFirstSheet] = useState("1")
  const [lastSheet, setLastSheet] = useState("1")
  const scope: ScopeDto = choice ?? (plan.data?.newRows ? "newRows" : "all")
  const printed = plan.data?.reprintSheets ?? null
  const sheets =
    scope === "reprint" ? reprintRange(firstSheet, lastSheet, printed) : null
  const sheetsInvalid = scope === "reprint" && sheets === null
  const names = plan.data ? fileNames(plan.data, scope, sheets) : null
  const running = run.state === "running"

  const start = (overwrite: boolean) => {
    if (!folder || sheetsInvalid) return
    setRun({ state: "running", progress: null })
    generateWithProgress(
      wristbandId,
      folder,
      scope,
      sheets,
      overwrite,
      (progress) =>
        // A late message must not reopen a finished run.
        setRun((current) =>
          current.state === "running" ? { state: "running", progress } : current
        )
    )
      .then((result) => {
        setRun({ state: "done", result, folder })
        toast.success(`Saved ${baseName(result.pdfPath)}`)
        for (const queryKey of [
          ["generate-plan", wristbandId],
          ["data", wristbandId],
          ["wristbands"],
          ["projects"],
          ["dashboard"],
        ]) {
          void queryClient.invalidateQueries({ queryKey })
        }
      })
      .catch((error: unknown) => {
        const exists = fieldError(error, "files")
        setRun(
          exists
            ? { state: "exists", message: exists }
            : { state: "failed", message: commandErrorMessage(error) }
        )
      })
  }

  const choose = () => {
    pickFolder(folder ?? undefined)
      .then((path) => {
        if (path) {
          setFolder(path)
          rememberFolder(path)
        }
      })
      .catch((error: unknown) => toast.error(commandErrorMessage(error)))
  }

  const rows = plan.data?.rowCount ?? 0
  const newRows = plan.data?.newRows ?? null
  const progress = run.state === "running" ? run.progress : null

  return (
    <>
      <DialogHeader>
        <DialogTitle>Generate</DialogTitle>
        <DialogDescription>
          {scope === "reprint"
            ? "Printed sheets again, as a print-ready PDF saved to a folder."
            : "The print-ready PDF and the data file, saved to a folder. The wristband is locked afterwards."}
        </DialogDescription>
      </DialogHeader>

      {plan.isPending ? (
        <p className="flex items-center gap-2 text-sm text-muted-foreground">
          <Spinner /> Reading the wristband…
        </p>
      ) : plan.isError ? (
        <p className="text-sm text-destructive" role="alert">
          {commandErrorMessage(plan.error)}
        </p>
      ) : run.state === "done" ? (
        <Alert>
          <IconCircleCheck />
          <AlertTitle>Done</AlertTitle>
          <AlertDescription className="break-all">
            {run.result.dataPath
              ? `Saved ${baseName(run.result.pdfPath)} and ${baseName(run.result.dataPath)} to ${run.folder}.`
              : `Saved ${baseName(run.result.pdfPath)} to ${run.folder}.`}
          </AlertDescription>
        </Alert>
      ) : (
        <div
          // min-w-0: a long folder path must not widen the dialog.
          className="flex min-w-0 flex-col gap-5"
          data-generating={running || undefined}
        >
          {(newRows || printed !== null) && (
            <FieldSet>
              <FieldLegend variant="label">Print</FieldLegend>
              <RadioGroup
                value={scope}
                disabled={running}
                onValueChange={(value) => {
                  if (
                    value === "all" ||
                    value === "newRows" ||
                    value === "reprint"
                  )
                    setChoice(value)
                }}
              >
                {newRows && (
                  <Field orientation="horizontal">
                    <RadioGroupItem value="newRows" id="scope-new" />
                    <FieldContent>
                      <FieldLabel htmlFor="scope-new" className="tabular-nums">
                        New rows only ({formatCount(newRows.firstRow)}–
                        {formatCount(newRows.lastRow)})
                      </FieldLabel>
                      <FieldDescription className="tabular-nums">
                        On new sheets, from PAGE.{" "}
                        {formatCount(newRows.firstSheet)}.
                      </FieldDescription>
                    </FieldContent>
                  </Field>
                )}
                <Field orientation="horizontal">
                  <RadioGroupItem value="all" id="scope-all" />
                  <FieldLabel htmlFor="scope-all" className="tabular-nums">
                    All rows (1–{formatCount(rows)})
                  </FieldLabel>
                </Field>
                {printed !== null && (
                  <Field orientation="horizontal" data-slot="scope-reprint">
                    <RadioGroupItem value="reprint" id="scope-reprint" />
                    <FieldContent>
                      <FieldLabel htmlFor="scope-reprint">
                        Reprint sheets
                      </FieldLabel>
                      <div className="flex flex-wrap items-center gap-2 text-sm tabular-nums">
                        <Input
                          aria-label="First sheet"
                          inputMode="numeric"
                          autoComplete="off"
                          className="w-20"
                          value={firstSheet}
                          disabled={running}
                          aria-invalid={sheetsInvalid || undefined}
                          onFocus={() => setChoice("reprint")}
                          onChange={(event) => {
                            setChoice("reprint")
                            setFirstSheet(event.target.value)
                          }}
                        />
                        <span>to</span>
                        <Input
                          aria-label="Last sheet"
                          inputMode="numeric"
                          autoComplete="off"
                          className="w-20"
                          value={lastSheet}
                          disabled={running}
                          aria-invalid={sheetsInvalid || undefined}
                          onFocus={() => setChoice("reprint")}
                          onChange={(event) => {
                            setChoice("reprint")
                            setLastSheet(event.target.value)
                          }}
                        />
                        <span className="text-muted-foreground">
                          of PAGE. 1–{formatCount(printed)}
                        </span>
                      </div>
                      <FieldDescription>
                        Exactly as printed, by the PAGE number on the sheet.
                        Only the PDF is written.
                      </FieldDescription>
                      {sheetsInvalid && (
                        <FieldError>
                          Choose sheets from 1 to {formatCount(printed)}.
                        </FieldError>
                      )}
                    </FieldContent>
                  </Field>
                )}
              </RadioGroup>
            </FieldSet>
          )}

          <Field className="min-w-0">
            <FieldLabel>Folder</FieldLabel>
            <div className="flex min-w-0 items-center gap-2">
              <Button
                variant="outline"
                onClick={choose}
                disabled={running}
                className="shrink-0"
              >
                <IconFolder data-icon="inline-start" />
                Choose folder…
              </Button>
              <span
                className="min-w-0 truncate text-sm text-muted-foreground"
                title={folder ?? undefined}
                data-slot="folder"
              >
                {folder ?? "No folder chosen"}
              </span>
            </div>
            {names && (
              <FieldDescription className="break-all" data-slot="file-names">
                {names.data
                  ? `Writes ${names.pdf} and ${names.data}.`
                  : `Writes ${names.pdf}.`}
              </FieldDescription>
            )}
          </Field>

          {running && (
            <div className="flex flex-col gap-2" data-slot="generate-progress">
              <Progress
                value={
                  progress
                    ? (progress.sheetsDone / progress.sheetsTotal) * 100
                    : 0
                }
              />
              <p className="text-sm text-muted-foreground tabular-nums">
                {progress
                  ? `Generating sheet ${formatCount(progress.sheetsDone)} of ${formatCount(progress.sheetsTotal)}…`
                  : "Checking the rows…"}
              </p>
            </div>
          )}

          {run.state === "failed" && (
            <Alert variant="destructive">
              <IconAlertTriangle />
              <AlertTitle>Nothing was generated</AlertTitle>
              <AlertDescription>{run.message}</AlertDescription>
            </Alert>
          )}
        </div>
      )}

      <DialogFooter>
        {run.state === "done" ? (
          <Button onClick={onClose}>Close</Button>
        ) : running ? (
          <Button
            variant="outline"
            onClick={() => {
              commands
                .cancelGenerate()
                .catch((error: unknown) =>
                  toast.error(commandErrorMessage(error))
                )
            }}
          >
            Cancel
          </Button>
        ) : (
          <>
            <Button variant="outline" onClick={onClose}>
              Close
            </Button>
            <Button
              disabled={!folder || !plan.data || sheetsInvalid}
              onClick={() => start(false)}
            >
              <IconPrinter data-icon="inline-start" />
              Generate
            </Button>
          </>
        )}
      </DialogFooter>

      <AlertDialog
        open={run.state === "exists"}
        onOpenChange={(next) => {
          if (!next) setRun({ state: "idle" })
        }}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Replace the existing files?</AlertDialogTitle>
            <AlertDialogDescription className="break-all">
              {run.state === "exists" ? run.message : ""}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>Cancel</AlertDialogCancel>
            <AlertDialogAction
              variant="destructive"
              onClick={() => start(true)}
            >
              Replace
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  )
}
