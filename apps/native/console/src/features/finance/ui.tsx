import { useId, useState } from "react"
import type { ComponentProps, FormEvent, ReactNode } from "react"
import { IconArrowLeft } from "@tabler/icons-react"
import { Link } from "@tanstack/react-router"
import { Button } from "@workspace/ui/components/button"
import { Badge } from "@workspace/ui/components/badge"
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@workspace/ui/components/dialog"
import { Field, FieldGroup, FieldLabel } from "@workspace/ui/components/field"
import { Input } from "@workspace/ui/components/input"
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@workspace/ui/components/select"
import { Spinner } from "@workspace/ui/components/spinner"
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@workspace/ui/components/table"
import { cn } from "@workspace/ui/lib/utils"

import { useT } from "@/lib/i18n"
import type {
  DateRange,
  EntryStatus,
  ExpenseStatus,
} from "@workspace/api-client"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { invalidRange, today } from "./format"

export function FinancePage({
  title,
  subtitle,
  actions,
  back,
  children,
}: {
  title: ReactNode
  subtitle?: ReactNode
  actions?: ReactNode
  back?: { to: "/journal" | "/cash-bank" | "/expenses"; label: string }
  children: ReactNode
}) {
  return (
    <div className="flex min-w-0 flex-1 flex-col gap-6 p-4 lg:p-6">
      <header className="flex flex-wrap items-end justify-between gap-4">
        <div className="flex flex-col gap-1">
          {back && (
            <Link
              to={back.to}
              className="mb-2 inline-flex w-fit items-center gap-1.5 text-sm text-muted-foreground underline-offset-4 hover:underline"
            >
              <IconArrowLeft className="size-4" aria-hidden />
              {back.label}
            </Link>
          )}
          <h1 className="font-heading text-2xl font-semibold tracking-tight">
            {title}
          </h1>
          {subtitle && (
            <div className="text-sm text-muted-foreground">{subtitle}</div>
          )}
        </div>
        {actions && <div className="flex flex-wrap gap-2">{actions}</div>}
      </header>
      {children}
    </div>
  )
}

export type SelectOption<TValue extends string = string> = {
  value: TValue
  label: string
  disabled?: boolean
}

export function FinanceSelect<TValue extends string>({
  id,
  label,
  value,
  items,
  onChange,
  disabled,
  invalid,
}: {
  id?: string
  label: string
  value: TValue | null
  items: Array<SelectOption<TValue>>
  onChange: (value: TValue | null) => void
  disabled?: boolean
  invalid?: boolean
}) {
  const t = useT()
  return (
    <Select
      value={value}
      items={items}
      onValueChange={onChange}
      disabled={disabled}
    >
      <SelectTrigger
        id={id}
        aria-label={label}
        aria-invalid={invalid}
        className="w-full"
      >
        <SelectValue placeholder={t("finance.choose")} />
      </SelectTrigger>
      <SelectContent alignItemWithTrigger={false} align="start">
        <SelectGroup>
          {items.map((item) => (
            <SelectItem
              key={item.value}
              value={item.value}
              disabled={item.disabled}
            >
              {item.label}
            </SelectItem>
          ))}
        </SelectGroup>
      </SelectContent>
    </Select>
  )
}

export function StatusBadge({
  status,
}: {
  status: EntryStatus | ExpenseStatus
}) {
  const t = useT()
  return (
    <Badge variant={status === "posted" ? "secondary" : "outline"}>
      {t(`finance.status.${status}`)}
    </Badge>
  )
}

export function DocumentTitle({
  number,
  status,
}: {
  number: string
  status: EntryStatus | ExpenseStatus
}) {
  return (
    <span className="flex items-center gap-3">
      <span className="font-mono">{number}</span>
      <StatusBadge status={status} />
    </span>
  )
}

export function AsyncButton({
  pending,
  children,
  disabled,
  ...props
}: ComponentProps<typeof Button> & { pending?: boolean }) {
  return (
    <Button {...props} disabled={disabled || pending}>
      {pending && <Spinner data-icon="inline-start" />}
      {children}
    </Button>
  )
}

export function FinanceTable({
  headings,
  children,
  className,
}: {
  headings: Array<string | { label: string; numeric: true }>
  children: ReactNode
  className?: string
}) {
  return (
    <div className="overflow-hidden rounded-lg border [contain:inline-size]">
      <Table className={className}>
        <TableHeader className="bg-muted/50">
          <TableRow>
            {headings.map((heading, index) => (
              <TableHead
                key={index}
                className={cn(typeof heading !== "string" && "text-right")}
              >
                {typeof heading === "string" ? heading : heading.label}
              </TableHead>
            ))}
          </TableRow>
        </TableHeader>
        <TableBody>{children}</TableBody>
      </Table>
    </div>
  )
}

export function EmptyRow({
  columns,
  children,
}: {
  columns: number
  children: ReactNode
}) {
  return (
    <TableRow>
      <TableCell
        colSpan={columns}
        className="h-20 text-center text-muted-foreground"
      >
        {children}
      </TableCell>
    </TableRow>
  )
}

export function QueryFailure({
  error,
  retry,
}: {
  error: unknown
  retry: () => void
}) {
  const t = useT()
  return (
    <div
      role="alert"
      className="flex flex-wrap items-center gap-3 rounded-lg border p-4 text-sm"
    >
      <p className="text-destructive">{commandErrorMessage(error)}</p>
      <Button variant="outline" size="sm" onClick={retry}>
        {t("finance.retry")}
      </Button>
    </div>
  )
}

export function DateRangeFields({
  dates,
  onChange,
}: {
  dates: DateRange
  onChange: (dates: DateRange) => void
}) {
  const t = useT()
  const id = useId()
  const invalid = invalidRange(dates)
  return (
    <FieldGroup className="w-auto flex-row flex-wrap gap-3">
      <Field className="w-40" data-invalid={invalid}>
        <FieldLabel htmlFor={`${id}-from`}>{t("finance.fromDate")}</FieldLabel>
        <Input
          id={`${id}-from`}
          type="date"
          aria-invalid={invalid}
          value={dates.from ?? ""}
          onChange={(event) =>
            onChange({ ...dates, from: event.target.value || null })
          }
        />
      </Field>
      <Field className="w-40" data-invalid={invalid}>
        <FieldLabel htmlFor={`${id}-to`}>{t("finance.toDate")}</FieldLabel>
        <Input
          id={`${id}-to`}
          type="date"
          aria-invalid={invalid}
          value={dates.to ?? ""}
          onChange={(event) =>
            onChange({ ...dates, to: event.target.value || null })
          }
        />
      </Field>
    </FieldGroup>
  )
}

export function FinanceDialog({
  title,
  description,
  action,
  busy,
  disabled,
  destructive,
  close,
  submit,
  children,
}: {
  title: string
  description?: string
  action: string
  busy: boolean
  disabled?: boolean
  destructive?: boolean
  close: () => void
  submit: () => void
  children?: ReactNode
}) {
  const t = useT()
  function onSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    if (!busy && !disabled) submit()
  }
  return (
    <Dialog open onOpenChange={(open) => !open && !busy && close()}>
      <DialogContent showCloseButton={false}>
        <form className="flex flex-col gap-4" onSubmit={onSubmit}>
          <DialogHeader>
            <DialogTitle>{title}</DialogTitle>
            {description && (
              <DialogDescription>{description}</DialogDescription>
            )}
          </DialogHeader>
          {children}
          <DialogFooter>
            <DialogClose
              render={
                <Button type="button" variant="outline" disabled={busy} />
              }
            >
              {t("common.cancel")}
            </DialogClose>
            <AsyncButton
              type="submit"
              pending={busy}
              disabled={disabled}
              variant={destructive ? "destructive" : "default"}
            >
              {action}
            </AsyncButton>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}

export function DatedAction({
  submit,
  ...props
}: Omit<
  ComponentProps<typeof FinanceDialog>,
  "submit" | "children" | "disabled"
> & {
  submit: (date: string) => void
}) {
  const id = useId()
  const t = useT()
  const [date, setDate] = useState(today)
  return (
    <FinanceDialog {...props} submit={() => submit(date)} disabled={!date}>
      <Field>
        <FieldLabel htmlFor={id}>{t("finance.reversalDate")}</FieldLabel>
        <Input
          id={id}
          type="date"
          value={date}
          disabled={props.busy}
          onChange={(event) => setDate(event.target.value)}
        />
      </Field>
    </FinanceDialog>
  )
}
