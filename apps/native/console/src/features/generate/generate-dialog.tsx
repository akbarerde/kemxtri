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
import { Link } from "@tanstack/react-router"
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

import { baseName, readFolder, rememberFolder } from "./folder"
import { generatePlanQuery } from "./queries"
import { commands } from "@/lib/ipc/bindings"
import type {
  GeneratePlanDto,
  GenerateProgressDto,
  GenerateResultDto,
  ScopeDto,
  SheetRangeDto,
} from "@/lib/ipc/bindings"
import {
  commandErrorMessage,
  fieldError,
  isCommandError,
} from "@/lib/ipc/errors"
import { pickFolder } from "@/lib/ipc/files"
import { generateWithProgress } from "@/lib/ipc/generate"
import { translate, useT } from "@/lib/i18n"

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
  | { state: "failed"; message: string; shortStock?: boolean }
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
  const t = useT()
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
        toast.success(
          translate("generate.savedToast", { file: baseName(result.pdfPath) })
        )
        for (const queryKey of [
          ["generate-plan", wristbandId],
          ["data", wristbandId],
          ["wristbands"],
          ["projects"],
          ["dashboard"],
          // Printed sheets left the material's stock.
          ["inventory"],
        ]) {
          void queryClient.invalidateQueries({ queryKey })
        }
      })
      .catch((error: unknown) => {
        const exists = fieldError(error, "files")
        setRun(
          exists
            ? { state: "exists", message: exists }
            : {
                state: "failed",
                message: commandErrorMessage(error),
                shortStock: isShortStock(error),
              }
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
        <DialogTitle>{t("generate.title")}</DialogTitle>
        <DialogDescription>
          {scope === "reprint"
            ? t("generate.reprintDescription")
            : t("generate.description")}
        </DialogDescription>
      </DialogHeader>

      {plan.isPending ? (
        <p className="flex items-center gap-2 text-sm text-muted-foreground">
          <Spinner /> {t("generate.reading")}
        </p>
      ) : plan.isError ? (
        <p className="text-sm text-destructive" role="alert">
          {commandErrorMessage(plan.error)}
        </p>
      ) : run.state === "done" ? (
        <Alert>
          <IconCircleCheck />
          <AlertTitle>{t("generate.done")}</AlertTitle>
          <AlertDescription className="break-all">
            {run.result.dataPath
              ? t("generate.savedBoth", {
                  pdf: baseName(run.result.pdfPath),
                  data: baseName(run.result.dataPath),
                  folder: run.folder,
                })
              : t("generate.savedPdf", {
                  pdf: baseName(run.result.pdfPath),
                  folder: run.folder,
                })}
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
              <FieldLegend variant="label">{t("generate.print")}</FieldLegend>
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
                        {t("generate.newRows", {
                          first: newRows.firstRow,
                          last: newRows.lastRow,
                        })}
                      </FieldLabel>
                      <FieldDescription className="tabular-nums">
                        {t("generate.newRowsHelp", {
                          page: newRows.firstSheet,
                        })}
                      </FieldDescription>
                    </FieldContent>
                  </Field>
                )}
                <Field orientation="horizontal">
                  <RadioGroupItem value="all" id="scope-all" />
                  <FieldLabel htmlFor="scope-all" className="tabular-nums">
                    {t("generate.allRows", { rows })}
                  </FieldLabel>
                </Field>
                {printed !== null && (
                  <Field orientation="horizontal" data-slot="scope-reprint">
                    <RadioGroupItem value="reprint" id="scope-reprint" />
                    <FieldContent>
                      <FieldLabel htmlFor="scope-reprint">
                        {t("generate.reprint")}
                      </FieldLabel>
                      <div className="flex flex-wrap items-center gap-2 text-sm tabular-nums">
                        <Input
                          aria-label={t("generate.firstSheet")}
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
                        <span>{t("generate.to")}</span>
                        <Input
                          aria-label={t("generate.lastSheet")}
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
                          {t("generate.ofPages", { printed })}
                        </span>
                      </div>
                      <FieldDescription>
                        {t("generate.reprintHelp")}
                      </FieldDescription>
                      {sheetsInvalid && (
                        <FieldError>
                          {t("error.generate.sheetRange", { printed })}
                        </FieldError>
                      )}
                    </FieldContent>
                  </Field>
                )}
              </RadioGroup>
            </FieldSet>
          )}

          <Field className="min-w-0">
            <FieldLabel>{t("generate.folder")}</FieldLabel>
            <div className="flex min-w-0 items-center gap-2">
              <Button
                variant="outline"
                onClick={choose}
                disabled={running}
                className="shrink-0"
              >
                <IconFolder data-icon="inline-start" />
                {t("generate.chooseFolder")}
              </Button>
              <span
                className="min-w-0 truncate text-sm text-muted-foreground"
                title={folder ?? undefined}
                data-slot="folder"
              >
                {folder ?? t("generate.noFolder")}
              </span>
            </div>
            {names && (
              <FieldDescription className="break-all" data-slot="file-names">
                {names.data
                  ? t("generate.writesBoth", {
                      pdf: names.pdf,
                      data: names.data,
                    })
                  : t("generate.writesPdf", { pdf: names.pdf })}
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
                  ? t("generate.progress", {
                      done: progress.sheetsDone,
                      total: progress.sheetsTotal,
                    })
                  : t("data.checking")}
              </p>
            </div>
          )}

          {run.state === "failed" && (
            <Alert variant="destructive">
              <IconAlertTriangle />
              <AlertTitle>{t("generate.nothing")}</AlertTitle>
              <AlertDescription>
                <p>{run.message}</p>
                {run.shortStock && (
                  <Button
                    variant="outline"
                    size="sm"
                    render={<Link to="/inventory" />}
                  >
                    {t("generate.openInventory")}
                  </Button>
                )}
              </AlertDescription>
            </Alert>
          )}
        </div>
      )}

      <DialogFooter>
        {run.state === "done" ? (
          <Button onClick={onClose}>{t("common.close")}</Button>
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
            {t("common.cancel")}
          </Button>
        ) : (
          <>
            <Button variant="outline" onClick={onClose}>
              {t("common.close")}
            </Button>
            <Button
              disabled={!folder || !plan.data || sheetsInvalid}
              onClick={() => start(false)}
            >
              <IconPrinter data-icon="inline-start" />
              {t("generate.title")}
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
            <AlertDialogTitle>{t("generate.replaceTitle")}</AlertDialogTitle>
            <AlertDialogDescription className="break-all">
              {run.state === "exists" ? run.message : ""}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t("common.cancel")}</AlertDialogCancel>
            <AlertDialogAction
              variant="destructive"
              onClick={() => start(true)}
            >
              {t("generate.replace")}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  )
}

/** Whether Generate stopped for want of material sheets. */
function isShortStock(error: unknown): boolean {
  return (
    isCommandError(error) && error.text.key === "error.inventory.shortStock"
  )
}
