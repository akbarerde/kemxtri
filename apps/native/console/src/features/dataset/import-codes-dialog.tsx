import { useEffect, useState } from "react"
import { useQuery } from "@tanstack/react-query"
import { IconAlertTriangle, IconCircleCheck } from "@tabler/icons-react"
import { toast } from "sonner"
import {
  Alert,
  AlertDescription,
  AlertTitle,
} from "@workspace/ui/components/alert"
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
import {
  Field,
  FieldContent,
  FieldDescription,
  FieldGroup,
  FieldLabel,
  FieldLegend,
  FieldSet,
} from "@workspace/ui/components/field"
import {
  RadioGroup,
  RadioGroupItem,
} from "@workspace/ui/components/radio-group"
import { Spinner } from "@workspace/ui/components/spinner"
import { Textarea } from "@workspace/ui/components/textarea"
import {
  ToggleGroup,
  ToggleGroupItem,
} from "@workspace/ui/components/toggle-group"

import { checkCodes, usePutCodes } from "./queries"
import type { CodeSource, Dataset } from "./queries"
import { formatQuantity } from "@/features/projects/quantity"
import { commands } from "@/lib/ipc/bindings"
import type {
  CodeCheckDto,
  RowProblemDto,
  TableDto,
  WristbandDto,
} from "@/lib/ipc/bindings"
import { commandErrorMessage, rowProblems } from "@/lib/ipc/errors"

/** What the dialog imports from: a picked file, or typed text. */
export type ImportTarget = { kind: "file"; path: string } | { kind: "typed" }

const CODE = /^[0-9A-Z $%*+\-./:]{1,15}$/

/** The column whose samples look most like codes (first one on a tie). */
function likelyCodeColumn(table: TableDto): number {
  let best = table.columns[0]?.index ?? 0
  let bestScore = -1
  for (const column of table.columns) {
    const score = column.samples.filter((s) => CODE.test(s)).length
    if (score > bestScore) {
      best = column.index
      bestScore = score
    }
  }
  return best
}

function fileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path
}

/** "Rows 3, 7 and 2 more: repeats row 1". */
export function describeProblem(problem: RowProblemDto, unit: string): string {
  const count = problem.rows.length + problem.more
  const rows = problem.rows.join(", ")
  const more =
    problem.more > 0 ? ` and ${formatQuantity(problem.more)} more` : ""
  return `${unit}${count === 1 ? "" : "s"} ${rows}${more}: ${problem.reason}`
}

interface ImportCodesDialogProps {
  wristband: WristbandDto
  dataset: Dataset
  target: ImportTarget
  onClose: () => void
}

/**
 * Imports codes from a file column or typed text: pick the column (files),
 * check every row, then replace the codes or add them.
 */
export function ImportCodesDialog({
  wristband,
  dataset,
  target,
  onClose,
}: ImportCodesDialogProps) {
  const canAppend = dataset.qrCount > 0 && dataset.qrSource !== "generated"
  const canReplace = !dataset.locked
  const [append, setAppend] = useState(!canReplace)
  const [column, setColumn] = useState<number | null>(null)
  const [hasHeader, setHasHeader] = useState<boolean | null>(null)
  const [text, setText] = useState("")
  const [typed, setTyped] = useState("")
  const put = usePutCodes()

  // Typed codes are checked a moment after typing stops.
  useEffect(() => {
    const timer = setTimeout(() => setTyped(text), 300)
    return () => clearTimeout(timer)
  }, [text])

  const table = useQuery({
    queryKey: ["code-table", target.kind === "file" ? target.path : ""],
    queryFn: () =>
      target.kind === "file"
        ? commands.readCodeTable(target.path)
        : Promise.reject(new Error("no file")),
    enabled: target.kind === "file",
    retry: false,
    // Read again each time the dialog opens: the file may have been fixed.
    gcTime: 0,
  })
  const pickedColumn =
    column ?? (table.data ? likelyCodeColumn(table.data) : null)
  const header = hasHeader ?? table.data?.hasHeader ?? false

  const source: CodeSource | null =
    target.kind === "file"
      ? table.data && pickedColumn !== null
        ? {
            kind: "file",
            path: target.path,
            column: pickedColumn,
            hasHeader: header,
          }
        : null
      : typed.trim() === ""
        ? null
        : { kind: "typed", text: typed }

  const check = useQuery({
    queryKey: ["code-check", wristband.id, source, append],
    queryFn: () => checkCodes(wristband.id, source as CodeSource, append),
    enabled: source !== null && (canReplace || canAppend),
    retry: false,
    staleTime: 0,
    gcTime: 0,
  })
  const result: CodeCheckDto | undefined = rowProblems(put.error) ?? check.data
  const ready =
    source !== null &&
    result !== undefined &&
    result.problems.length === 0 &&
    !check.isFetching &&
    !put.isPending
  const unit = target.kind === "file" ? "Row" : "Line"

  const apply = () => {
    if (!source) return
    put.mutate(
      { wristbandId: wristband.id, source, append },
      {
        onSuccess: (next) => {
          toast.success(
            append
              ? `Codes added: ${formatQuantity(next.qrCount)} in all`
              : `${formatQuantity(next.qrCount)} codes imported`
          )
          onClose()
        },
      }
    )
  }

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="sm:max-w-2xl">
        <DialogHeader>
          <DialogTitle>
            {target.kind === "file" ? "Import codes" : "Type or paste codes"}
          </DialogTitle>
          <DialogDescription>
            {target.kind === "file"
              ? fileName(target.path)
              : "One code per line. Empty lines are skipped."}
          </DialogDescription>
        </DialogHeader>

        <div className="flex max-h-[60vh] flex-col gap-6 overflow-y-auto">
          {target.kind === "file" && table.isPending && (
            <p className="flex items-center gap-2 text-sm text-muted-foreground">
              <Spinner /> Reading the file…
            </p>
          )}
          {target.kind === "file" && table.isError && (
            <Alert variant="destructive">
              <IconAlertTriangle />
              <AlertTitle>The file can&apos;t be used</AlertTitle>
              <AlertDescription>
                {commandErrorMessage(table.error)}
              </AlertDescription>
            </Alert>
          )}

          {target.kind === "file" && table.data && (
            <FieldGroup>
              <FieldSet>
                <FieldLegend variant="label">Column with the codes</FieldLegend>
                <RadioGroup
                  value={String(pickedColumn)}
                  onValueChange={(value) => setColumn(Number(value))}
                >
                  {table.data.columns.map((c) => (
                    <Field key={c.index} orientation="horizontal">
                      <RadioGroupItem
                        value={String(c.index)}
                        id={`code-column-${c.index}`}
                      />
                      <FieldContent>
                        <FieldLabel htmlFor={`code-column-${c.index}`}>
                          {c.header}
                        </FieldLabel>
                        <FieldDescription className="truncate font-mono">
                          {c.samples.join("  ·  ") || "Empty"}
                        </FieldDescription>
                      </FieldContent>
                    </Field>
                  ))}
                </RadioGroup>
              </FieldSet>
              <Field orientation="horizontal">
                <Checkbox
                  id="code-has-header"
                  checked={header}
                  onCheckedChange={(checked) => setHasHeader(checked === true)}
                />
                <FieldLabel htmlFor="code-has-header">
                  The first row is a header
                </FieldLabel>
              </Field>
            </FieldGroup>
          )}

          {target.kind === "typed" && (
            <Textarea
              aria-label="Codes, one per line"
              value={text}
              onChange={(event) => setText(event.target.value)}
              rows={8}
              className="font-mono"
              spellCheck={false}
              placeholder={"VVIP-0001\nVVIP-0002"}
            />
          )}

          {canReplace && canAppend && (
            <Field>
              <FieldLabel id="code-mode">These codes</FieldLabel>
              <ToggleGroup
                aria-labelledby="code-mode"
                variant="outline"
                value={[append ? "add" : "replace"]}
                onValueChange={(next: Array<unknown>) => {
                  if (next[0] === "add") setAppend(true)
                  if (next[0] === "replace") setAppend(false)
                }}
              >
                <ToggleGroupItem value="replace">
                  Replace the current codes
                </ToggleGroupItem>
                <ToggleGroupItem value="add">
                  Add after record {formatQuantity(dataset.qrCount)}
                </ToggleGroupItem>
              </ToggleGroup>
            </Field>
          )}
          {!canReplace && !canAppend && (
            <p className="text-sm text-muted-foreground">
              This wristband was exported: its codes can&apos;t change. Unlock
              it first.
            </p>
          )}

          {check.isError && (
            <Alert variant="destructive">
              <IconAlertTriangle />
              <AlertTitle>The codes can&apos;t be checked</AlertTitle>
              <AlertDescription>
                {commandErrorMessage(check.error)}
              </AlertDescription>
            </Alert>
          )}
          {result && result.problems.length > 0 && (
            <Alert variant="destructive">
              <IconAlertTriangle />
              <AlertTitle>Some codes can&apos;t be used</AlertTitle>
              <AlertDescription>
                <ul className="flex list-disc flex-col gap-1 pl-4">
                  {result.problems.map((problem) => (
                    <li key={problem.reason} className="tabular-nums">
                      {describeProblem(problem, unit)}
                    </li>
                  ))}
                </ul>
              </AlertDescription>
            </Alert>
          )}
          {result && result.problems.length === 0 && (
            <Alert>
              <IconCircleCheck />
              <AlertTitle className="tabular-nums">
                {formatQuantity(result.codeCount)}{" "}
                {result.codeCount === 1 ? "code" : "codes"} ready
              </AlertTitle>
              <AlertDescription className="tabular-nums">
                {result.skippedEmpty > 0 &&
                  `${formatQuantity(result.skippedEmpty)} empty ${
                    result.skippedEmpty === 1 ? "cell" : "cells"
                  } skipped. `}
                {result.otherProjectCount > 0 &&
                  `${formatQuantity(result.otherProjectCount)} of these codes are also used in other projects.`}
              </AlertDescription>
            </Alert>
          )}
          {put.isError && !rowProblems(put.error) && (
            <Alert variant="destructive">
              <IconAlertTriangle />
              <AlertTitle>The codes were not saved</AlertTitle>
              <AlertDescription>
                {commandErrorMessage(put.error)}
              </AlertDescription>
            </Alert>
          )}
        </div>

        <DialogFooter>
          <Button variant="outline" onClick={onClose}>
            Cancel
          </Button>
          <Button disabled={!ready} onClick={apply}>
            {(put.isPending || check.isFetching) && (
              <Spinner data-icon="inline-start" />
            )}
            {append
              ? "Add codes"
              : dataset.qrCount > 0
                ? "Replace codes"
                : "Use these codes"}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
