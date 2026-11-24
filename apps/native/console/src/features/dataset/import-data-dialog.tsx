import { useState } from "react"
import { useQuery } from "@tanstack/react-query"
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

import { rowsLabel } from "./column-format"
import { useImportData } from "./queries"
import type { Data } from "./queries"
import { commands } from "@/lib/ipc/bindings"
import type { WristbandDto } from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"

const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path

interface ImportDataDialogProps {
  wristband: WristbandDto
  data: Data
  path: string
  onClose: () => void
}

/** Shows a data file's columns and first rows, then imports every row. */
export function ImportDataDialog({
  wristband,
  data,
  path,
  onClose,
}: ImportDataDialogProps) {
  const [header, setHeader] = useState<boolean | null>(null)
  const preview = useQuery({
    queryKey: ["data-file", path],
    queryFn: () => commands.previewDataFile(path),
    retry: false,
    // Read again each time: the file may have been fixed.
    gcTime: 0,
  })
  const importData = useImportData()
  const table = preview.data
  const hasHeader = header ?? table?.hasHeader ?? false
  const names = table ? (hasHeader ? table.columns : table.plainColumns) : []
  const sample = table
    ? hasHeader
      ? table.samples
      : [table.firstRow, ...table.samples.slice(0, 2)]
    : []
  const rows = table ? table.rowCount - (hasHeader ? 1 : 0) : 0

  const submit = () =>
    importData.mutate(
      { wristbandId: wristband.id, path, hasHeader },
      {
        onSuccess: (next) => {
          toast.success(`${rowsLabel(next.rowCount)} imported`)
          onClose()
        },
      }
    )

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="sm:max-w-3xl">
        <DialogHeader>
          <DialogTitle>Import data</DialogTitle>
          <DialogDescription>{fileName(path)}</DialogDescription>
        </DialogHeader>

        <div className="flex max-h-[60vh] flex-col gap-4 overflow-y-auto">
          {preview.isPending && (
            <p className="flex items-center gap-2 text-sm text-muted-foreground">
              <Spinner /> Reading the file…
            </p>
          )}
          {preview.isError && (
            <Alert variant="destructive">
              <IconAlertTriangle />
              <AlertTitle>This file can&apos;t be imported</AlertTitle>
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
                  The first row is a header
                </FieldLabel>
              </Field>
              <div className="overflow-hidden rounded-lg border">
                <Table>
                  <TableHeader className="bg-muted">
                    <TableRow>
                      {names.map((name) => (
                        <TableHead key={name}>{name}</TableHead>
                      ))}
                    </TableRow>
                  </TableHeader>
                  <TableBody>
                    {sample.map((cells, i) => (
                      <TableRow key={i}>
                        {cells.map((cell, j) => (
                          <TableCell key={j} className="max-w-48 truncate">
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
              <p className="text-sm text-muted-foreground tabular-nums">
                {rowsLabel(rows)} · {names.length}{" "}
                {names.length === 1 ? "column" : "columns"}. The quantity
                becomes {rows.toLocaleString("en-US")}.
              </p>
              {data.source !== null && (
                <Alert>
                  <IconAlertTriangle />
                  <AlertTitle>This replaces the current data.</AlertTitle>
                  <AlertDescription>
                    Its UIDs are retired and never used again.
                  </AlertDescription>
                </Alert>
              )}
            </>
          )}
          {importData.isError && (
            <Alert variant="destructive">
              <IconAlertTriangle />
              <AlertTitle>The data was not imported</AlertTitle>
              <AlertDescription>
                {commandErrorMessage(importData.error)}
              </AlertDescription>
            </Alert>
          )}
        </div>

        <DialogFooter>
          <Button variant="outline" onClick={onClose}>
            Cancel
          </Button>
          <Button
            disabled={!table || rows < 1 || importData.isPending}
            onClick={submit}
          >
            {importData.isPending && <Spinner data-icon="inline-start" />}
            Import {rowsLabel(rows)}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
