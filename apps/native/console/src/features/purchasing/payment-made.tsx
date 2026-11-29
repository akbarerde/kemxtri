import { useId, useState } from "react"
import { useSuspenseQuery } from "@tanstack/react-query"
import { useNavigate } from "@tanstack/react-router"
import { Button } from "@workspace/ui/components/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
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

import { DocumentJournal } from "@/features/finance/document-journal"
import {
  PaymentAccountField,
  usePaymentAccounts,
} from "@/features/finance/payment-account"
import { formatMoney, inputNumber } from "@/features/inventory/format"
import { useT } from "@/lib/i18n"
import { commands } from "@/lib/ipc/bindings"
import type {
  PurchaseBillDto_Serialize as PurchaseBillDto,
  PurchasePaymentMethod,
} from "@/lib/ipc/bindings"
import {
  ConfirmAction,
  DateField,
  Detail,
  DetailsSection,
  DocumentFrame,
  NotesField,
  SupplierDetails,
} from "./document-ui"
import {
  documentLink,
  formatDate,
  localDate,
  offsetMinutes,
  paymentMadeQuery,
  scaledInput,
  usePurchaseMutation,
} from "./model"

const methods = ["cash", "transfer", "other"] as const

export function PaymentMadePage({ id }: { id: string }) {
  const t = useT()
  const { data: payment } = useSuspenseQuery(paymentMadeQuery(id))
  const mutation = usePurchaseMutation()
  return (
    <DocumentFrame
      summary={payment.summary}
      actions={
        payment.summary.status === "recorded" && (
          <ConfirmAction
            label={t("purchasing.voidPayment")}
            description={t("purchasing.voidPaymentConfirm")}
            pending={mutation.isPending}
            danger
            onConfirm={() =>
              mutation.mutateAsync({ run: () => commands.voidPaymentMade(id) })
            }
          />
        )
      }
    >
      <DetailsSection>
        <dl className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
          <SupplierDetails supplier={payment.summary.supplier} />
          <Detail label={t("purchasing.date")}>
            {formatDate(payment.summary.date, t)}
          </Detail>
          <Detail label={t("purchasing.amount")}>
            <span className="font-medium tabular-nums">
              {formatMoney(payment.summary.total, t)}
            </span>
          </Detail>
          <Detail label={t("purchasing.method")}>
            {t(`purchasing.method.${payment.method}`)}
          </Detail>
          <Detail label={t("purchasing.reference")}>
            {payment.reference || "—"}
          </Detail>
          {payment.notes && (
            <Detail
              className="sm:col-span-2 xl:col-span-3"
              label={t("purchasing.notes")}
            >
              <span className="whitespace-pre-wrap">{payment.notes}</span>
            </Detail>
          )}
        </dl>
        <DocumentJournal
          source="purchase_payment"
          sourceId={id}
          cashSide="credit"
        />
      </DetailsSection>
    </DocumentFrame>
  )
}

export function PaymentDialog({
  bill,
  disabled,
}: {
  bill: PurchaseBillDto
  disabled: boolean
}) {
  const t = useT()
  const navigate = useNavigate()
  const mutation = usePurchaseMutation()
  const pending = mutation.isPending
  const [open, setOpen] = useState(false)
  const [date, setDate] = useState("")
  const [amount, setAmount] = useState("")
  const [method, setMethod] = useState<PurchasePaymentMethod>("transfer")
  const [reference, setReference] = useState("")
  const [notes, setNotes] = useState("")
  const [selectedAccount, setSelectedAccount] = useState<string | null>(null)
  const picker = usePaymentAccounts(selectedAccount, open)
  const { accountId } = picker
  const amountField = useId()
  const methodField = useId()
  const referenceField = useId()
  const outstanding = bill.outstanding ?? 0
  const sen = scaledInput(amount, t, 2, outstanding)
  const valid = Boolean(date) && sen !== null && sen > 0 && accountId !== null
  const options = methods.map((value) => ({
    value,
    label: t(`purchasing.method.${value}`),
  }))

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (pending) return
        setOpen(next)
        if (next) {
          setDate(localDate())
          setAmount(inputNumber(outstanding, t))
          setMethod("transfer")
          setReference("")
          setNotes("")
          setSelectedAccount(null)
        }
      }}
    >
      <DialogTrigger render={<Button />} disabled={disabled}>
        {t("purchasing.recordPayment")}
      </DialogTrigger>
      <DialogContent className="max-h-[90dvh] overflow-y-auto">
        <DialogHeader>
          <DialogTitle>{t("purchasing.recordPayment")}</DialogTitle>
          <DialogDescription>
            {bill.summary.number} · {t("purchasing.outstanding")}{" "}
            {formatMoney(outstanding, t)}
          </DialogDescription>
        </DialogHeader>
        <form
          className="flex flex-col gap-4"
          onSubmit={(event) => {
            event.preventDefault()
            if (!valid) return
            mutation.mutate({
              run: async () => {
                const payment = await commands.recordPaymentMade(
                  bill.summary.id,
                  {
                    date,
                    amount: sen / 100,
                    method,
                    reference,
                    notes,
                  },
                  accountId,
                  offsetMinutes()
                )
                setOpen(false)
                await navigate(documentLink("payment", payment.summary.id))
              },
            })
          }}
        >
          <FieldGroup className="grid gap-4 sm:grid-cols-2">
            <DateField
              label={t("purchasing.date")}
              value={date}
              onChange={setDate}
              disabled={pending}
              required
            />
            <Field data-invalid={sen === null || sen === 0}>
              <FieldLabel htmlFor={amountField}>
                {t("purchasing.amount")}
              </FieldLabel>
              <Input
                id={amountField}
                inputMode="decimal"
                value={amount}
                disabled={pending}
                aria-invalid={sen === null || sen === 0}
                onChange={(event) => setAmount(event.target.value)}
              />
            </Field>
            <Field>
              <FieldLabel htmlFor={methodField}>
                {t("purchasing.method")}
              </FieldLabel>
              <Select
                items={options}
                value={method}
                disabled={pending}
                onValueChange={(value) => {
                  if (value) setMethod(value)
                }}
              >
                <SelectTrigger id={methodField}>
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectGroup>
                    {options.map((option) => (
                      <SelectItem key={option.value} value={option.value}>
                        {option.label}
                      </SelectItem>
                    ))}
                  </SelectGroup>
                </SelectContent>
              </Select>
            </Field>
            <Field>
              <FieldLabel htmlFor={referenceField}>
                {t("purchasing.reference")}
              </FieldLabel>
              <Input
                id={referenceField}
                value={reference}
                disabled={pending}
                maxLength={60}
                onChange={(event) => setReference(event.target.value)}
              />
            </Field>
            <PaymentAccountField
              label={t("finance.paidFrom")}
              picker={picker}
              disabled={pending}
              onChange={setSelectedAccount}
            />
          </FieldGroup>
          <NotesField value={notes} onChange={setNotes} disabled={pending} />
          <DialogFooter>
            <Button
              type="button"
              variant="outline"
              disabled={pending}
              onClick={() => setOpen(false)}
            >
              {t("common.cancel")}
            </Button>
            <Button type="submit" disabled={!valid || pending}>
              {pending && <Spinner data-icon="inline-start" />}
              {t("purchasing.recordPayment")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
