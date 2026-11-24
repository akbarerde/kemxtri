import { useState } from "react"
import { IconAlertTriangle, IconPlus, IconTrash } from "@tabler/icons-react"
import { toast } from "sonner"
import {
  Alert,
  AlertDescription,
  AlertTitle,
} from "@workspace/ui/components/alert"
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
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@workspace/ui/components/dropdown-menu"
import { Input } from "@workspace/ui/components/input"
import { Label } from "@workspace/ui/components/label"
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@workspace/ui/components/select"
import { Spinner } from "@workspace/ui/components/spinner"
import { cn } from "@workspace/ui/lib/utils"

import {
  FORMAT_LABELS,
  MAX_COLUMNS,
  checkColumn,
  checkNames,
  cleanPrefix,
  digitsOnly,
  newColumn,
  rowsLabel,
  toColumnInput,
} from "./column-format"
import type { ColumnDraft, ColumnFormat } from "./column-format"
import { useCreateData } from "./queries"
import type { Data } from "./queries"
import type { WristbandDto } from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"

const FORMATS: Array<ColumnFormat> = ["uid", "sequential", "static"]

interface CreateDataDialogProps {
  wristband: WristbandDto
  data: Data
  onClose: () => void
}

/** Builds the data from UID, Sequential Number and Static columns. */
export function CreateDataDialog({
  wristband,
  data,
  onClose,
}: CreateDataDialogProps) {
  const prefix = cleanPrefix(wristband.category)
  const [nextKey, setNextKey] = useState(2)
  const [columns, setColumns] = useState<Array<ColumnDraft>>(() => {
    const uid = newColumn("uid", 0, prefix, [])
    return [uid, newColumn("sequential", 1, prefix, [uid.name])]
  })
  const create = useCreateData()
  const rows = wristband.quantity
  const names = checkNames(columns)
  const checks = new Map(columns.map((c) => [c.key, checkColumn(c, rows)]))
  const ready =
    names.error === null &&
    names.byKey.size === 0 &&
    [...checks.values()].every((check) => check.error === null)

  const change = (key: number, patch: Partial<ColumnDraft>) =>
    setColumns((current) =>
      current.map((c) => (c.key === key ? { ...c, ...patch } : c))
    )
  const add = (format: ColumnFormat) => {
    setColumns((current) => [
      ...current,
      newColumn(
        format,
        nextKey,
        prefix,
        current.map((c) => c.name)
      ),
    ])
    setNextKey((key) => key + 1)
  }

  const submit = () =>
    create.mutate(
      { wristbandId: wristband.id, columns: columns.map(toColumnInput) },
      {
        onSuccess: (next) => {
          toast.success(`${rowsLabel(next.rowCount)} created`)
          onClose()
        },
      }
    )

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="sm:max-w-4xl">
        <DialogHeader>
          <DialogTitle>Create Data</DialogTitle>
          <DialogDescription>
            One row per wristband: {rowsLabel(rows)}. Add the columns the
            wristband prints.
          </DialogDescription>
        </DialogHeader>

        <div className="flex max-h-[60vh] flex-col gap-3 overflow-y-auto pr-1">
          {data.source !== null && (
            <Alert>
              <IconAlertTriangle />
              <AlertTitle>This replaces the current data.</AlertTitle>
              <AlertDescription>
                Its UIDs are retired and never used again.
              </AlertDescription>
            </Alert>
          )}
          <ul className="flex flex-col gap-3">
            {columns.map((column, index) => (
              <ColumnRow
                key={column.key}
                index={index}
                column={column}
                nameError={names.byKey.get(column.key) ?? null}
                check={checks.get(column.key) ?? { error: null, example: "" }}
                canRemove={columns.length > 1}
                onChange={(patch) => change(column.key, patch)}
                onRemove={() =>
                  setColumns((current) =>
                    current.filter((c) => c.key !== column.key)
                  )
                }
              />
            ))}
          </ul>
          <div>
            <DropdownMenu>
              <DropdownMenuTrigger
                disabled={columns.length >= MAX_COLUMNS}
                render={<Button variant="outline" size="sm" />}
              >
                <IconPlus data-icon="inline-start" />
                Add Column
              </DropdownMenuTrigger>
              <DropdownMenuContent align="start" className="w-48">
                {FORMATS.map((format) => (
                  <DropdownMenuItem key={format} onClick={() => add(format)}>
                    {FORMAT_LABELS[format]}
                  </DropdownMenuItem>
                ))}
              </DropdownMenuContent>
            </DropdownMenu>
          </div>
          {names.error && (
            <p className="text-sm text-destructive" role="alert">
              {names.error}
            </p>
          )}
          {create.isError && (
            <Alert variant="destructive">
              <IconAlertTriangle />
              <AlertTitle>The data was not created</AlertTitle>
              <AlertDescription>
                {commandErrorMessage(create.error)}
              </AlertDescription>
            </Alert>
          )}
        </div>

        <DialogFooter>
          <Button variant="outline" onClick={onClose}>
            Cancel
          </Button>
          <Button disabled={!ready || create.isPending} onClick={submit}>
            {create.isPending && <Spinner data-icon="inline-start" />}
            Create {rowsLabel(rows)}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}

interface ColumnRowProps {
  index: number
  column: ColumnDraft
  nameError: string | null
  check: { error: string | null; example: string }
  canRemove: boolean
  onChange: (patch: Partial<ColumnDraft>) => void
  onRemove: () => void
}

function ColumnRow({
  index,
  column,
  nameError,
  check,
  canRemove,
  onChange,
  onRemove,
}: ColumnRowProps) {
  const id = `column-${column.key}`
  const error = nameError ?? check.error

  return (
    <li
      className={cn(
        "flex flex-col gap-2 rounded-lg border p-3",
        error && "border-destructive/60"
      )}
      aria-label={`Column ${index + 1}`}
    >
      <div className="flex flex-wrap items-end gap-3">
        <Cell label="Name" htmlFor={`${id}-name`}>
          <Input
            id={`${id}-name`}
            value={column.name}
            onChange={(event) => onChange({ name: event.target.value })}
            aria-invalid={nameError !== null}
            autoComplete="off"
            className="w-44"
          />
        </Cell>
        <Cell label="Format" htmlFor={`${id}-format`}>
          <Select
            value={column.format}
            onValueChange={(value) => {
              if (
                value === "uid" ||
                value === "sequential" ||
                value === "static"
              ) {
                onChange({ format: value })
              }
            }}
            items={FORMATS.map((format) => ({
              label: FORMAT_LABELS[format],
              value: format,
            }))}
          >
            <SelectTrigger id={`${id}-format`} className="w-44">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectGroup>
                {FORMATS.map((format) => (
                  <SelectItem key={format} value={format}>
                    {FORMAT_LABELS[format]}
                  </SelectItem>
                ))}
              </SelectGroup>
            </SelectContent>
          </Select>
        </Cell>
        {column.format !== "static" && (
          <Cell label="Prefix" htmlFor={`${id}-prefix`}>
            <Input
              id={`${id}-prefix`}
              value={column.prefix}
              onChange={(event) =>
                onChange({ prefix: cleanPrefix(event.target.value) })
              }
              autoComplete="off"
              spellCheck={false}
              className="w-24 font-mono uppercase"
            />
          </Cell>
        )}
        {column.format === "uid" && (
          <Cell label="Hexadecimal" htmlFor={`${id}-length`}>
            <Input
              id={`${id}-length`}
              value={column.length}
              onChange={(event) =>
                onChange({ length: digitsOnly(event.target.value).slice(0, 2) })
              }
              inputMode="numeric"
              autoComplete="off"
              className="w-24 tabular-nums"
            />
          </Cell>
        )}
        {column.format === "sequential" && (
          <>
            <Cell label="Digits" htmlFor={`${id}-digits`}>
              <Input
                id={`${id}-digits`}
                value={column.digits}
                onChange={(event) =>
                  onChange({
                    digits: digitsOnly(event.target.value).slice(0, 1),
                  })
                }
                inputMode="numeric"
                autoComplete="off"
                className="w-20 tabular-nums"
              />
            </Cell>
            <Cell label="First number" htmlFor={`${id}-start`}>
              <Input
                id={`${id}-start`}
                value={column.start}
                onChange={(event) =>
                  onChange({
                    start: digitsOnly(event.target.value).slice(0, 7),
                  })
                }
                inputMode="numeric"
                autoComplete="off"
                className="w-28 tabular-nums"
              />
            </Cell>
          </>
        )}
        {column.format === "static" && (
          <Cell label="Text" htmlFor={`${id}-value`}>
            <Input
              id={`${id}-value`}
              value={column.value}
              onChange={(event) => onChange({ value: event.target.value })}
              autoComplete="off"
              className="w-56"
              placeholder="For example Gate A"
            />
          </Cell>
        )}
        <Button
          variant="ghost"
          size="icon"
          className="ml-auto text-muted-foreground"
          disabled={!canRemove}
          onClick={onRemove}
        >
          <IconTrash />
          <span className="sr-only">Remove column {column.name}</span>
        </Button>
      </div>
      <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 text-sm">
        <span className="font-mono text-muted-foreground">
          {check.example || " "}
        </span>
        {error && (
          <span className="text-destructive" role="alert">
            {error}
          </span>
        )}
      </div>
    </li>
  )
}

function Cell({
  label,
  htmlFor,
  children,
}: {
  label: string
  htmlFor: string
  children: React.ReactNode
}) {
  return (
    <div className="flex flex-col gap-1.5">
      <Label htmlFor={htmlFor} className="text-xs text-muted-foreground">
        {label}
      </Label>
      {children}
    </div>
  )
}
