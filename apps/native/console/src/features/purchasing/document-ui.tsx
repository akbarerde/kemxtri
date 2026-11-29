import { useId, useState } from "react"
import type { ReactNode } from "react"
import { useQuery } from "@tanstack/react-query"
import { Link } from "@tanstack/react-router"
import { IconArrowLeft } from "@tabler/icons-react"
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@workspace/ui/components/alert-dialog"
import { Badge } from "@workspace/ui/components/badge"
import { Button } from "@workspace/ui/components/button"
import { Field, FieldLabel } from "@workspace/ui/components/field"
import { Input } from "@workspace/ui/components/input"
import { Separator } from "@workspace/ui/components/separator"
import { Spinner } from "@workspace/ui/components/spinner"
import { Textarea } from "@workspace/ui/components/textarea"
import { cn } from "@workspace/ui/lib/utils"

import { formatMoney } from "@/features/inventory/format"
import { useT } from "@/lib/i18n"
import { commandErrorMessage } from "@/lib/ipc/errors"
import type {
  BillPaymentStatus,
  PurchaseAmountsDto_Serialize as PurchaseAmountsDto,
  PurchaseKind,
  PurchaseStatus,
  PurchaseSummaryDto_Serialize as PurchaseSummaryDto,
  SupplierSnapshot,
} from "@/lib/ipc/bindings"
import { documentLink, purchasePage, purchaseRelatedQuery } from "./model"

export function PurchaseStatusBadge({
  status,
}: {
  status: PurchaseStatus | BillPaymentStatus
}) {
  const t = useT()
  const variant =
    status === "void" || status === "cancelled" || status === "overdue"
      ? "destructive"
      : status === "draft" || status === "unpaid"
        ? "outline"
        : "secondary"
  return <Badge variant={variant}>{t(`purchasing.status.${status}`)}</Badge>
}

export function DocumentFrame({
  summary,
  actions,
  children,
}: {
  summary: PurchaseSummaryDto
  actions: ReactNode
  children: ReactNode
}) {
  const t = useT()
  return (
    <div className="mx-auto flex w-full max-w-7xl flex-1 flex-col gap-6 p-4 lg:p-6">
      <header className="flex flex-col items-start gap-3">
        <Link
          to={purchasePage(summary.kind).list}
          className="inline-flex items-center gap-1.5 text-sm text-muted-foreground underline-offset-4 hover:text-foreground hover:underline"
        >
          <IconArrowLeft className="size-4" />
          {t(purchasePage(summary.kind).label)}
        </Link>
        <div className="flex w-full flex-wrap items-center justify-between gap-3">
          <div className="flex flex-wrap items-center gap-2.5">
            <h1 className="font-heading text-2xl font-semibold tracking-tight">
              {summary.number}
            </h1>
            <PurchaseStatusBadge status={summary.status} />
            {summary.paymentStatus && (
              <PurchaseStatusBadge status={summary.paymentStatus} />
            )}
          </div>
          <div className="flex flex-wrap items-center gap-2">{actions}</div>
        </div>
      </header>
      <div className="grid items-start gap-6 min-[1440px]:grid-cols-[minmax(0,1fr)_15rem]">
        <div className="flex min-w-0 flex-col gap-6">{children}</div>
        <RelatedDocuments kind={summary.kind} id={summary.id} />
      </div>
    </div>
  )
}

function RelatedDocuments({ kind, id }: { kind: PurchaseKind; id: string }) {
  const t = useT()
  const related = useQuery(purchaseRelatedQuery(kind, id))
  return (
    <section
      aria-label={t("purchasing.related")}
      className="min-w-0 rounded-lg border p-4"
    >
      <h2 className="font-heading text-base font-medium">
        {t("purchasing.related")}
      </h2>
      {related.isPending ? (
        <Spinner
          className="mt-3"
          role="status"
          aria-label={t("purchasing.related")}
        />
      ) : related.isError && !related.data ? (
        <p className="mt-2 text-sm text-destructive">
          {commandErrorMessage(related.error)}
        </p>
      ) : related.data.length ? (
        <ul className="mt-2 grid gap-1">
          {related.data.map((doc) => (
            <li key={doc.id} className="min-w-0">
              <Link
                {...documentLink(doc.kind, doc.id)}
                className="flex min-w-0 items-center justify-between gap-2 rounded-md px-2 py-1.5 hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
              >
                <span className="flex min-w-0 flex-col">
                  <span className="text-xs text-muted-foreground">
                    {t(purchasePage(doc.kind).singular)}
                  </span>
                  <span
                    className="truncate font-mono text-xs font-medium"
                    title={doc.number}
                  >
                    {doc.number}
                  </span>
                </span>
                <PurchaseStatusBadge status={doc.status} />
              </Link>
            </li>
          ))}
        </ul>
      ) : (
        <p className="mt-2 text-sm text-muted-foreground">
          {t("purchasing.noRelated")}
        </p>
      )}
    </section>
  )
}

export function ConfirmAction({
  label,
  description,
  pending,
  disabled,
  danger,
  onConfirm,
}: {
  label: string
  description: string
  pending?: boolean
  disabled?: boolean
  danger?: boolean
  onConfirm: () => Promise<void>
}) {
  const t = useT()
  const [open, setOpen] = useState(false)
  return (
    <AlertDialog
      open={open}
      onOpenChange={(next) => {
        if (!pending) setOpen(next)
      }}
    >
      <AlertDialogTrigger
        render={
          <Button type="button" variant={danger ? "outline" : "default"} />
        }
        disabled={pending || disabled}
      >
        {label}
      </AlertDialogTrigger>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>{label}</AlertDialogTitle>
          <AlertDialogDescription>{description}</AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel disabled={pending}>
            {t("common.cancel")}
          </AlertDialogCancel>
          <AlertDialogAction
            type="button"
            variant={danger ? "destructive" : "default"}
            disabled={pending}
            onClick={() =>
              void onConfirm().then(
                () => setOpen(false),
                () => undefined
              )
            }
          >
            {pending && <Spinner data-icon="inline-start" />}
            {label}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}

export function DeleteDraftAction({
  number,
  pending,
  onConfirm,
}: {
  number: string
  pending: boolean
  onConfirm: () => Promise<void>
}) {
  const t = useT()
  return (
    <ConfirmAction
      label={t("purchasing.deleteDraft")}
      description={t("common.deleteNamed", { name: number })}
      danger
      pending={pending}
      onConfirm={onConfirm}
    />
  )
}

export function DateField({
  label,
  value,
  onChange,
  required,
  hint,
  disabled,
}: {
  label: string
  value: string
  onChange: (value: string) => void
  required?: boolean
  hint?: string
  disabled?: boolean
}) {
  const id = useId()
  return (
    <Field>
      <FieldLabel htmlFor={id}>{label}</FieldLabel>
      <Input
        id={id}
        type="date"
        value={value}
        onChange={(event) => onChange(event.target.value)}
        disabled={disabled}
        required={required}
        aria-invalid={required && !value}
        max="9999-12-31"
        min="0001-01-01"
        aria-describedby={hint ? id + "-hint" : undefined}
      />
      {hint && (
        <p className="text-xs text-muted-foreground" id={id + "-hint"}>
          {hint}
        </p>
      )}
    </Field>
  )
}

export function NotesField({
  value,
  onChange,
  disabled,
}: {
  value: string
  onChange: (value: string) => void
  disabled?: boolean
}) {
  const t = useT()
  const id = useId()
  return (
    <Field>
      <FieldLabel htmlFor={id}>{t("purchasing.notes")}</FieldLabel>
      <Textarea
        id={id}
        rows={3}
        value={value}
        disabled={disabled}
        maxLength={500}
        onChange={(event) => onChange(event.target.value)}
      />
    </Field>
  )
}

export function DetailsSection({ children }: { children: ReactNode }) {
  const t = useT()
  return (
    <section className="flex flex-col gap-4 rounded-lg border p-4">
      <h2 className="font-heading text-lg font-medium">
        {t("purchasing.details")}
      </h2>
      {children}
    </section>
  )
}

export function Detail({
  label,
  className,
  children,
}: {
  label: string
  className?: string
  children: ReactNode
}) {
  return (
    <div className={cn("flex min-w-0 flex-col gap-1", className)}>
      <dt className="text-sm text-muted-foreground">{label}</dt>
      <dd className="text-sm wrap-break-word">{children}</dd>
    </div>
  )
}

export function SupplierDetails({ supplier }: { supplier: SupplierSnapshot }) {
  const t = useT()
  return (
    <Detail label={t("purchasing.supplier")}>
      <span className="font-medium">{supplier.name}</span>
      <span className="ml-2 font-mono text-xs text-muted-foreground">
        {supplier.code}
      </span>
      {supplier.address && (
        <span className="block whitespace-pre-wrap">{supplier.address}</span>
      )}
      {supplier.city && <span className="block">{supplier.city}</span>}
      {supplier.taxId && (
        <span className="block">
          {t("purchasing.taxId")} {supplier.taxId}
        </span>
      )}
    </Detail>
  )
}

export function Totals({
  amounts,
  payment,
}: {
  amounts: PurchaseAmountsDto
  payment?: { paid: number; outstanding: number }
}) {
  const t = useT()
  return (
    <dl className="ml-auto flex w-full max-w-72 flex-col gap-2 text-sm tabular-nums">
      <div className="flex justify-between gap-3">
        <dt className="text-muted-foreground">{t("purchasing.subtotal")}</dt>
        <dd>{formatMoney(amounts.subtotal, t)}</dd>
      </div>
      {amounts.taxRateBp !== null && (
        <div className="flex justify-between gap-3">
          <dt className="text-muted-foreground">
            {t("purchasing.taxWithRate", { rate: amounts.taxRateBp / 100 })}
          </dt>
          <dd>{formatMoney(amounts.tax, t)}</dd>
        </div>
      )}
      <div className="flex justify-between gap-3 font-medium">
        <dt>{t("purchasing.total")}</dt>
        <dd>{formatMoney(amounts.total, t)}</dd>
      </div>
      {payment && (
        <>
          <Separator />
          <div className="flex justify-between gap-3">
            <dt className="text-muted-foreground">
              {t("purchasing.paidAmount")}
            </dt>
            <dd>{formatMoney(payment.paid, t)}</dd>
          </div>
          <div className="flex justify-between gap-3 font-medium">
            <dt>{t("purchasing.outstanding")}</dt>
            <dd>{formatMoney(payment.outstanding, t)}</dd>
          </div>
        </>
      )}
    </dl>
  )
}
