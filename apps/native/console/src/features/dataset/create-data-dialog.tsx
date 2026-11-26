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
  FORMAT_LABEL_KEYS,
  MAX_COLUMNS,
  checkColumn,
  checkNames,
  cleanPrefix,
  digitsOnly,
  fromColumn,
  newColumn,
  sameColumns,
  toColumnInput,
} from "./column-format"
import type { ColumnDraft, ColumnFormat } from "./column-format"
import { useCreateData } from "./queries"
import type { Data } from "./queries"
import type { WristbandDto } from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { useT } from "@/lib/i18n"
import { translateMessage } from "@/lib/i18n/error-match"

const FORMATS: Array<ColumnFormat> = ["uid", "sequential", "static"]

interface CreateDataDialogProps {
  wristband: WristbandDto
  data: Data
  /** "edit" starts from the created data's columns and creates it again. */
  mode: "create" | "edit"
  onClose: () => void
}

/**
 * Builds the data from UID, Sequential Number and Static columns. It
 * starts with no columns; Edit starts from the current ones.
 */
export function CreateDataDialog({
  wristband,
  data,
  mode,
  onClose,
}: CreateDataDialogProps) {
  const prefix = cleanPrefix(wristband.category)
  const t = useT()
  const rowsText = (count: number) => t("data.rows", { count })
  const editing = mode === "edit"
  const [columns, setColumns] = useState<Array<ColumnDraft>>(() =>
    editing
      ? data.columns.flatMap((c, key) => fromColumn(c, key, prefix) ?? [])
      : []
  )
  const [nextKey, setNextKey] = useState(columns.length)
  const create = useCreateData()
  const rows = wristband.quantity
  const names = checkNames(columns)
  const checks = new Map(columns.map((c) => [c.key, checkColumn(c, rows)]))
  const unchanged = editing && sameColumns(columns, data.columns)
  const ready =
    !unchanged &&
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
          const done = rowsText(next.rowCount)
          toast.success(
            editing
              ? t("data.recreated", { rows: done })
              : t("data.created", { rows: done })
          )
          onClose()
        },
      }
    )

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="sm:max-w-4xl">
        <DialogHeader>
          <DialogTitle>
            {editing ? t("data.editData") : t("data.createData")}
          </DialogTitle>
          <DialogDescription>
            {editing
              ? t("data.editDescription", { rows: rowsText(rows) })
              : t("data.createDescription", { rows: rowsText(rows) })}
          </DialogDescription>
        </DialogHeader>

        <div className="flex max-h-[60vh] flex-col gap-3 overflow-y-auto pr-1">
          {data.source !== null && (
            <Alert>
              <IconAlertTriangle />
              <AlertTitle>
                {editing ? t("data.recreatesTitle") : t("data.replacesTitle")}
              </AlertTitle>
              <AlertDescription>
                {editing
                  ? t("data.recreatesDescription")
                  : t("data.replacesDescription")}
              </AlertDescription>
            </Alert>
          )}
          {columns.length === 0 && (
            <div className="flex flex-col items-center gap-1 rounded-lg border border-dashed p-6 text-center">
              <p className="text-sm font-medium">{t("data.noColumnsTitle")}</p>
              <p className="text-sm text-muted-foreground">
                {t("data.noColumnsDescription")}
              </p>
            </div>
          )}
          <ul className="flex flex-col gap-3">
            {columns.map((column, index) => (
              <ColumnRow
                key={column.key}
                index={index}
                column={column}
                nameError={names.byKey.get(column.key) ?? null}
                check={checks.get(column.key) ?? { error: null, example: "" }}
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
                {t("data.addColumn")}
              </DropdownMenuTrigger>
              <DropdownMenuContent align="start" className="w-48">
                {FORMATS.map((format) => (
                  <DropdownMenuItem key={format} onClick={() => add(format)}>
                    {t(FORMAT_LABEL_KEYS[format])}
                  </DropdownMenuItem>
                ))}
              </DropdownMenuContent>
            </DropdownMenu>
          </div>
          {names.error && columns.length > 0 && (
            <p className="text-sm text-destructive" role="alert">
              {translateMessage(names.error, t)}
            </p>
          )}
          {create.isError && (
            <Alert variant="destructive">
              <IconAlertTriangle />
              <AlertTitle>{t("data.notCreated")}</AlertTitle>
              <AlertDescription>
                {commandErrorMessage(create.error)}
              </AlertDescription>
            </Alert>
          )}
        </div>

        <DialogFooter>
          <Button variant="outline" onClick={onClose}>
            {t("common.cancel")}
          </Button>
          <Button disabled={!ready || create.isPending} onClick={submit}>
            {create.isPending && <Spinner data-icon="inline-start" />}
            {editing
              ? t("data.recreateRows", { rows: rowsText(rows) })
              : t("data.createRows", { rows: rowsText(rows) })}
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
  onChange: (patch: Partial<ColumnDraft>) => void
  onRemove: () => void
}

function ColumnRow({
  index,
  column,
  nameError,
  check,
  onChange,
  onRemove,
}: ColumnRowProps) {
  const id = `column-${column.key}`
  const t = useT()
  const rawError = nameError ?? check.error
  const error = rawError && translateMessage(rawError, t)

  return (
    <li
      className={cn(
        "flex flex-col gap-2 rounded-lg border p-3",
        error && "border-destructive/60"
      )}
      aria-label={t("data.columnN", { n: index + 1 })}
    >
      <div className="flex flex-wrap items-end gap-3">
        <Cell label={t("common.name")} htmlFor={`${id}-name`}>
          <Input
            id={`${id}-name`}
            value={column.name}
            onChange={(event) => onChange({ name: event.target.value })}
            aria-invalid={nameError !== null}
            autoComplete="off"
            className="w-44"
          />
        </Cell>
        <Cell label={t("data.cell.format")} htmlFor={`${id}-format`}>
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
              label: t(FORMAT_LABEL_KEYS[format]),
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
                    {t(FORMAT_LABEL_KEYS[format])}
                  </SelectItem>
                ))}
              </SelectGroup>
            </SelectContent>
          </Select>
        </Cell>
        {column.format !== "static" && (
          <Cell label={t("data.cell.prefix")} htmlFor={`${id}-prefix`}>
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
          <Cell label={t("data.cell.hex")} htmlFor={`${id}-length`}>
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
            <Cell label={t("data.cell.digits")} htmlFor={`${id}-digits`}>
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
            <Cell label={t("data.cell.start")} htmlFor={`${id}-start`}>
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
          <Cell label={t("data.cell.text")} htmlFor={`${id}-value`}>
            <Input
              id={`${id}-value`}
              value={column.value}
              onChange={(event) => onChange({ value: event.target.value })}
              autoComplete="off"
              className="w-56"
              placeholder={t("data.textPlaceholder")}
            />
          </Cell>
        )}
        <Button
          variant="ghost"
          size="icon"
          className="ml-auto text-muted-foreground"
          onClick={onRemove}
        >
          <IconTrash />
          <span className="sr-only">
            {t("data.removeColumn", { name: column.name })}
          </span>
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
