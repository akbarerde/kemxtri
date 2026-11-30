import { useRef, useState } from "react"
import { useQueries, useQueryClient } from "@tanstack/react-query"
import {
  IconAlertTriangle,
  IconCircleCheck,
  IconCircleDashed,
  IconFolder,
  IconPlayerStop,
  IconPrinter,
} from "@tabler/icons-react"
import { toast } from "sonner"
import { Button } from "@workspace/ui/components/button"
import { Checkbox } from "@workspace/ui/components/checkbox"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@workspace/ui/components/dialog"
import { Field, FieldLabel } from "@workspace/ui/components/field"
import { Progress } from "@workspace/ui/components/progress"
import { Spinner } from "@workspace/ui/components/spinner"
import { cn } from "@workspace/ui/lib/utils"

import { baseName, readFolder, rememberFolder } from "./folder"
import { generatePlanQuery } from "./queries"
import { commands } from "@/lib/ipc/bindings"
import type {
  GeneratePlanDto,
  GenerateProgressDto,
  WristbandDto,
} from "@/lib/ipc/bindings"
import { commandErrorMessage, fieldError } from "@/lib/ipc/errors"
import { pickFolder } from "@/lib/ipc/files"
import { generateWithProgress } from "@/lib/ipc/generate"
import { translate, useT } from "@/lib/i18n"

/** Where one wristband of the batch is. */
type Item =
  | { state: "waiting" }
  | { state: "running"; progress: GenerateProgressDto | null }
  | { state: "done"; pdf: string }
  | { state: "skipped"; message: string }
  | { state: "failed"; message: string }
  | { state: "cancelled" }

/** A wristband can be generated once its canvas is saved. */
export const canGenerate = (w: WristbandDto) => w.status !== "in_progress"

interface BatchGenerateDialogProps {
  wristbands: ReadonlyArray<WristbandDto>
  open: boolean
  onOpenChange: (open: boolean) => void
}

/**
 * Generates several wristbands into one folder, one after the other: each
 * its PDF and data file, New rows only where rows were added since its
 * last print, otherwise all rows.
 */
export function BatchGenerateDialog({
  wristbands,
  open,
  onOpenChange,
}: BatchGenerateDialogProps) {
  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        // A run can't be left running behind a closed dialog.
        if (!next && document.querySelector("[data-generating]")) return
        onOpenChange(next)
      }}
    >
      <DialogContent className="sm:max-w-2xl">
        {open && (
          <BatchForm
            wristbands={wristbands}
            onClose={() => onOpenChange(false)}
          />
        )}
      </DialogContent>
    </Dialog>
  )
}

function BatchForm({
  wristbands,
  onClose,
}: {
  wristbands: ReadonlyArray<WristbandDto>
  onClose: () => void
}) {
  const t = useT()
  const queryClient = useQueryClient()
  const ready = wristbands.filter(canGenerate)
  const plans = useQueries({
    queries: ready.map((w) => generatePlanQuery(w.id)),
  })
  const planOf = (id: string): GeneratePlanDto | undefined =>
    plans[ready.findIndex((w) => w.id === id)]?.data
  const [folder, setFolder] = useState<string | null>(readFolder)
  const [replace, setReplace] = useState(false)
  const [items, setItems] = useState<Partial<Record<string, Item>>>({})
  const [phase, setPhase] = useState<"idle" | "running" | "done">("idle")
  const stop = useRef(false)
  // Read through a function: Cancel sets it while a run is awaited.
  const stopped = () => stop.current
  const running = phase === "running"
  const planning = plans.some((p) => p.isPending)

  const set = (id: string, item: Item) =>
    setItems((current) => ({ ...current, [id]: item }))

  const start = async () => {
    if (!folder) return
    stop.current = false
    setPhase("running")
    setItems(Object.fromEntries(ready.map((w) => [w.id, { state: "waiting" }])))
    let done = 0
    for (const w of ready) {
      if (stopped()) {
        set(w.id, { state: "cancelled" })
        continue
      }
      const plan = planOf(w.id)
      set(w.id, { state: "running", progress: null })
      try {
        const result = await generateWithProgress(
          w.id,
          folder,
          plan?.newRows ? "newRows" : "all",
          null,
          replace,
          (progress) =>
            setItems((current) =>
              current[w.id]?.state === "running"
                ? { ...current, [w.id]: { state: "running", progress } }
                : current
            )
        )
        done += 1
        set(w.id, { state: "done", pdf: baseName(result.pdfPath) })
      } catch (error: unknown) {
        const exists = fieldError(error, "files")
        set(
          w.id,
          stopped()
            ? { state: "cancelled" }
            : exists
              ? { state: "skipped", message: exists }
              : { state: "failed", message: commandErrorMessage(error) }
        )
      }
    }
    setPhase("done")
    for (const queryKey of [
      ["generate-plan"],
      ["data"],
      ["wristbands"],
      ["projects"],
      ["dashboard"],
      ["inventory"],
      ["finance"],
    ]) {
      void queryClient.invalidateQueries({ queryKey })
    }
    toast.success(
      translate("generate.batchToast", { done, count: ready.length })
    )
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

  const scopeText = (w: WristbandDto) => {
    const plan = planOf(w.id)
    if (!plan) return null
    return plan.newRows
      ? t("generate.newRows", {
          first: plan.newRows.firstRow,
          last: plan.newRows.lastRow,
        })
      : t("generate.allRows", { rows: plan.rowCount })
  }
  const finished = Object.values(items).filter(
    (item) => item?.state === "done"
  ).length

  return (
    <>
      <DialogHeader>
        <DialogTitle>
          {t("generate.batchTitle", { count: wristbands.length })}
        </DialogTitle>
        <DialogDescription>{t("generate.batchDescription")}</DialogDescription>
      </DialogHeader>

      <div
        className="flex min-w-0 flex-col gap-5"
        data-generating={running || undefined}
      >
        <ul className="flex max-h-[45vh] flex-col divide-y overflow-y-auto rounded-lg border">
          {wristbands.map((w) => {
            const item: Item | undefined = canGenerate(w)
              ? items[w.id]
              : { state: "skipped", message: t("generate.notReady") }
            return (
              <li
                key={w.id}
                className="flex flex-col gap-1.5 px-3 py-2.5"
                data-slot="batch-item"
              >
                <div className="flex items-center gap-2">
                  <ItemIcon item={item} />
                  <span className="truncate font-medium">{w.name}</span>
                  <span className="truncate text-sm text-muted-foreground">
                    {w.projectName}
                  </span>
                  <span className="ml-auto shrink-0 text-sm text-muted-foreground tabular-nums">
                    {canGenerate(w) && scopeText(w)}
                  </span>
                </div>
                {item?.state === "running" && (
                  <div className="flex items-center gap-3 pl-6">
                    <Progress
                      className="flex-1"
                      value={
                        item.progress
                          ? (item.progress.sheetsDone /
                              item.progress.sheetsTotal) *
                            100
                          : 0
                      }
                    />
                    <span className="shrink-0 text-xs text-muted-foreground tabular-nums">
                      {item.progress
                        ? t("generate.progress", {
                            done: item.progress.sheetsDone,
                            total: item.progress.sheetsTotal,
                          })
                        : t("data.checking")}
                    </span>
                  </div>
                )}
                {item &&
                  item.state !== "running" &&
                  item.state !== "waiting" && (
                    <p
                      className={cn(
                        "pl-6 text-sm break-all",
                        item.state === "failed"
                          ? "text-destructive"
                          : "text-muted-foreground"
                      )}
                    >
                      {item.state === "done"
                        ? t("generate.batchSaved", { pdf: item.pdf })
                        : item.state === "cancelled"
                          ? t("generate.batchCancelled")
                          : item.message}
                    </p>
                  )}
              </li>
            )
          })}
        </ul>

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
            >
              {folder ?? t("generate.noFolder")}
            </span>
          </div>
        </Field>
        <Field orientation="horizontal">
          <Checkbox
            id="batch-replace"
            checked={replace}
            disabled={running}
            onCheckedChange={(checked) => setReplace(checked)}
          />
          <FieldLabel htmlFor="batch-replace">
            {t("generate.replaceExisting")}
          </FieldLabel>
        </Field>
      </div>

      <DialogFooter className="items-center">
        {phase === "done" && (
          <p className="mr-auto text-sm text-muted-foreground tabular-nums">
            {t("generate.batchSummary", {
              done: finished,
              count: ready.length,
            })}
          </p>
        )}
        {running ? (
          <Button
            variant="outline"
            onClick={() => {
              stop.current = true
              commands
                .cancelGenerate()
                .catch((error: unknown) =>
                  toast.error(commandErrorMessage(error))
                )
            }}
          >
            <IconPlayerStop data-icon="inline-start" />
            {t("common.cancel")}
          </Button>
        ) : (
          <>
            <Button variant="outline" onClick={onClose}>
              {t("common.close")}
            </Button>
            {phase === "idle" && (
              <Button
                disabled={!folder || ready.length === 0 || planning}
                onClick={() => void start()}
              >
                {planning ? (
                  <Spinner data-icon="inline-start" />
                ) : (
                  <IconPrinter data-icon="inline-start" />
                )}
                {t("generate.batchStart", { count: ready.length })}
              </Button>
            )}
          </>
        )}
      </DialogFooter>
    </>
  )
}

function ItemIcon({ item }: { item: Item | undefined }) {
  const className = "size-4 shrink-0"
  switch (item?.state) {
    case "running":
      return <Spinner className={className} />
    case "done":
      return (
        <IconCircleCheck
          className={cn(className, "text-green-600 dark:text-green-400")}
        />
      )
    case "failed":
    case "skipped":
      return (
        <IconAlertTriangle
          className={cn(
            className,
            item.state === "failed" ? "text-destructive" : "text-amber-500"
          )}
        />
      )
    default:
      return (
        <IconCircleDashed className={cn(className, "text-muted-foreground")} />
      )
  }
}
