import { useState } from "react"
import { useQuery } from "@tanstack/react-query"
import type { UseQueryResult } from "@tanstack/react-query"
import { IconAlertTriangle } from "@tabler/icons-react"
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
import { Field, FieldLabel } from "@workspace/ui/components/field"
import { Spinner } from "@workspace/ui/components/spinner"
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@workspace/ui/components/table"
import {
  ToggleGroup,
  ToggleGroupItem,
} from "@workspace/ui/components/toggle-group"

import { useAppendData, useImportData } from "./queries"
import type { Data } from "./queries"
import { useT } from "@/lib/i18n"
import { commands } from "@/lib/ipc/bindings"
import type { AppendCheckDto, WristbandDto } from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"

const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path

/** Add the file's rows after the data, or replace the data with them. */
export type ImportMode = "add" | "replace"

interface ImportDataDialogProps {
  wristband: WristbandDto
  data: Data
  path: string
  /** The mode the dialog opens in. */
  mode: ImportMode
  onClose: () => void
}

/**
 * Shows a data file's columns and first rows, then adds them after the
 * imported data or replaces the data with every row.
 */
export function ImportDataDialog({
  wristband,
  data,
  path,
  mode: initialMode,
  onClose,
}: ImportDataDialogProps) {
  const t = useT()
  const rowsText = (count: number) => t("data.rows", { count })
  // Rows can be added only to imported data; replacing needs it unlocked.
  const canAdd = data.source === "imported"
  const canReplace = !data.locked
  const [mode, setMode] = useState<ImportMode>(
    canAdd && (initialMode === "add" || !canReplace) ? "add" : "replace"
  )
  const [header, setHeader] = useState<boolean | null>(null)
  const preview = useQuery({
    queryKey: ["data-file", path],
    queryFn: () => commands.previewDataFile(path),
    retry: false,
    // Read again each time: the file may have been fixed.
    gcTime: 0,
  })
  const table = preview.data
  const hasHeader = header ?? table?.hasHeader ?? false
  const adding = mode === "add"
  const check = useQuery({
    queryKey: ["data-append", wristband.id, path, hasHeader, data.rowCount],
    queryFn: () => commands.checkDataAppend(wristband.id, path, hasHeader),
    enabled: adding && table !== undefined,
    retry: false,
    gcTime: 0,
  })
  const importData = useImportData()
  const appendData = useAppendData()
  const saving = adding ? appendData : importData
  const names = table ? (hasHeader ? table.columns : table.plainColumns) : []
  const sample = table
    ? hasHeader
      ? table.samples
      : [table.firstRow, ...table.samples.slice(0, 2)]
    : []
  const rows = table ? table.rowCount - (hasHeader ? 1 : 0) : 0
  const ready = adding ? check.isSuccess : table !== undefined && rows >= 1

  const submit = () => {
    const input = { wristbandId: wristband.id, path, hasHeader }
    const onSuccess = (next: Data) => {
      toast.success(
        adding
          ? t("data.added", { rows: rowsText(next.rowCount - data.rowCount) })
          : t("data.imported", { rows: rowsText(next.rowCount) })
      )
      onClose()
    }
    if (adding) appendData.mutate(input, { onSuccess })
    else importData.mutate(input, { onSuccess })
  }

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="sm:max-w-3xl">
        <DialogHeader>
          <DialogTitle>
            {adding ? t("data.addRows") : t("data.importTitle")}
          </DialogTitle>
          <DialogDescription>{fileName(path)}</DialogDescription>
        </DialogHeader>

        <div className="flex max-h-[60vh] flex-col gap-4 overflow-y-auto">
          {canAdd && canReplace && (
            <ToggleGroup
              aria-label={t("data.importMode")}
              variant="outline"
              className="self-start"
              disabled={saving.isPending}
              value={[mode]}
              onValueChange={(next: Array<unknown>) => {
                const value = next[0]
                if (value === "add" || value === "replace") setMode(value)
              }}
            >
              <ToggleGroupItem value="add" className="tabular-nums">
                {t("data.addAfterRow", { row: data.rowCount })}
              </ToggleGroupItem>
              <ToggleGroupItem value="replace">
                {t("data.replace")}
              </ToggleGroupItem>
            </ToggleGroup>
          )}
          {preview.isPending && (
            <p className="flex items-center gap-2 text-sm text-muted-foreground">
              <Spinner /> {t("data.reading")}
            </p>
          )}
          {preview.isError && (
            <Alert variant="destructive">
              <IconAlertTriangle />
              <AlertTitle>{t("data.cantImport")}</AlertTitle>
              <AlertDescription>
                {commandErrorMessage(preview.error)}
              </AlertDescription>
            </Alert>
          )}
          {table && (
            <>
              <Field orientation="horizontal">
                <Checkbox
                  id="data-header"
                  checked={hasHeader}
                  onCheckedChange={(checked) => setHeader(checked)}
                />
                <FieldLabel htmlFor="data-header">
                  {t("data.firstRowHeader")}
                </FieldLabel>
              </Field>
              <div className="overflow-hidden rounded-lg border">
                <Table>
                  <TableHeader className="bg-muted">
                    <TableRow>
                      {names.map((name) => (
                        <TableHead key={name} className="px-4">
                          {name}
                        </TableHead>
                      ))}
                    </TableRow>
                  </TableHeader>
                  <TableBody>
                    {sample.map((cells, i) => (
                      <TableRow key={i}>
                        {cells.map((cell, j) => (
                          <TableCell key={j} className="max-w-48 truncate px-4">
                            {cell || (
                              <span className="text-muted-foreground">—</span>
                            )}
                          </TableCell>
                        ))}
                      </TableRow>
                    ))}
                  </TableBody>
                </Table>
              </div>
              {adding ? (
                <AppendSummary data={data} check={check} />
              ) : (
                <>
                  <p className="text-sm text-muted-foreground tabular-nums">
                    {t("data.importSummary", {
                      rows: rowsText(rows),
                      columns: t("data.columns", { count: names.length }),
                      quantity: rows,
                    })}
                  </p>
                  {data.source !== null && (
                    <Alert>
                      <IconAlertTriangle />
                      <AlertTitle>{t("data.replacesTitle")}</AlertTitle>
                      <AlertDescription>
                        {t("data.replacesDescription")}
                      </AlertDescription>
                    </Alert>
                  )}
                </>
              )}
            </>
          )}
          {saving.isError && (
            <Alert variant="destructive">
              <IconAlertTriangle />
              <AlertTitle>
                {adding ? t("data.notAdded") : t("data.notImported")}
              </AlertTitle>
              <AlertDescription>
                {commandErrorMessage(saving.error)}
              </AlertDescription>
            </Alert>
          )}
        </div>

        <DialogFooter>
          <Button variant="outline" onClick={onClose}>
            {t("common.cancel")}
          </Button>
          <Button disabled={!ready || saving.isPending} onClick={submit}>
            {saving.isPending && <Spinner data-icon="inline-start" />}
            {adding
              ? check.data
                ? t("data.addRowsCount", {
                    rows: rowsText(check.data.rowCount),
                  })
                : t("data.addRows")
              : t("data.importRows", { rows: rowsText(rows) })}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}

/** Where the rows go, the new quantity, and rows the data already has. */
function AppendSummary({
  data,
  check,
}: {
  data: Data
  check: UseQueryResult<AppendCheckDto>
}) {
  const t = useT()
  if (check.isPending) {
    return (
      <p className="flex items-center gap-2 text-sm text-muted-foreground">
        <Spinner /> {t("data.checking")}
      </p>
    )
  }
  if (check.isError) {
    return (
      <Alert variant="destructive">
        <IconAlertTriangle />
        <AlertTitle>{t("data.cantAdd")}</AlertTitle>
        <AlertDescription>{commandErrorMessage(check.error)}</AlertDescription>
      </Alert>
    )
  }
  const { rowCount, duplicateCount } = check.data
  return (
    <>
      <p className="text-sm text-muted-foreground tabular-nums">
        {t("data.appendSummary", {
          rows: t("data.rows", { count: rowCount }),
          row: data.rowCount,
          quantity: data.rowCount + rowCount,
        })}
      </p>
      {duplicateCount > 0 && (
        <Alert>
          <IconAlertTriangle />
          <AlertTitle className="tabular-nums">
            {t("data.duplicates", { count: duplicateCount })}
          </AlertTitle>
          <AlertDescription>{t("data.duplicatesHelp")}</AlertDescription>
        </Alert>
      )}
    </>
  )
}
