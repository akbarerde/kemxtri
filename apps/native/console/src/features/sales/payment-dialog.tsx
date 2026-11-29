import { useState } from "react"
import { useNavigate } from "@tanstack/react-router"
import { Button } from "@workspace/ui/components/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@workspace/ui/components/dialog"
import { Field, FieldGroup, FieldLabel } from "@workspace/ui/components/field"
import { Input } from "@workspace/ui/components/input"
import { Spinner } from "@workspace/ui/components/spinner"
import { Textarea } from "@workspace/ui/components/textarea"

import {
  PaymentAccountField,
  usePaymentAccounts,
} from "@/features/finance/payment-account"
import { formatMoney, inputNumber } from "@/features/inventory/format"
import { useT } from "@/lib/i18n"
import { commands } from "@/lib/ipc/bindings"
import type {
  PaymentMethod,
  SalesDocumentDto_Serialize as SalesDocumentDto,
} from "@/lib/ipc/bindings"

import { parsePrice } from "./amounts"
import { DateField } from "./document-details"
import { documentLink, today, utcOffsetMinutes } from "./documents"
import { useSalesMutation } from "./queries"
import { SalesSelect } from "./select-field"

const methods = ["cash", "transfer", "other"] as const

export function PaymentDialog({
  invoice,
  onClose,
}: {
  invoice: SalesDocumentDto
  onClose: () => void
}) {
  const t = useT()
  const navigate = useNavigate()
  const [date, setDate] = useState(today)
  const [amount, setAmount] = useState(() =>
    inputNumber(invoice.outstanding, t)
  )
  const [method, setMethod] = useState<PaymentMethod>("transfer")
  const [reference, setReference] = useState("")
  const [notes, setNotes] = useState("")
  const [selectedAccount, setSelectedAccount] = useState<string | null>(null)
  const picker = usePaymentAccounts(selectedAccount)
  const record = useSalesMutation<string>()
  const value = parsePrice(amount, t)
  const invalid =
    value === null || value <= 0 || value > (invoice.outstanding ?? 0)

  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open && !record.isPending) onClose()
      }}
    >
      <DialogContent
        showCloseButton={false}
        className="max-h-[90dvh] overflow-y-auto sm:max-w-md"
      >
        <DialogHeader>
          <DialogTitle>{t("sales.recordPayment")}</DialogTitle>
          <DialogDescription>
            {t("sales.paymentBalance", {
              number: invoice.summary.number,
              balance: formatMoney(invoice.outstanding, t),
            })}
          </DialogDescription>
        </DialogHeader>
        <FieldGroup className="grid gap-4 sm:grid-cols-2">
          <DateField
            id="payment-date"
            label={t("sales.date")}
            value={date}
            disabled={record.isPending}
            onChange={setDate}
          />
          <Field data-invalid={invalid || undefined}>
            <FieldLabel htmlFor="payment-amount">
              {t("sales.amount")}
            </FieldLabel>
            <Input
              id="payment-amount"
              inputMode="decimal"
              value={amount}
              aria-invalid={invalid || undefined}
              onChange={(event) => setAmount(event.target.value)}
              disabled={record.isPending}
            />
          </Field>
          <Field>
            <FieldLabel htmlFor="payment-method">
              {t("sales.method")}
            </FieldLabel>
            <SalesSelect
              id="payment-method"
              label={t("sales.method")}
              className="w-full"
              value={method}
              items={methods.map((entry) => ({
                value: entry,
                label: t(`sales.method.${entry}`),
              }))}
              disabled={record.isPending}
              onChange={setMethod}
            />
          </Field>
          <Field>
            <FieldLabel htmlFor="payment-reference">
              {t("sales.reference")}
            </FieldLabel>
            <Input
              id="payment-reference"
              value={reference}
              maxLength={60}
              disabled={record.isPending}
              onChange={(event) => setReference(event.target.value)}
            />
          </Field>
          <PaymentAccountField
            label={t("finance.receivedInto")}
            picker={picker}
            disabled={record.isPending}
            onChange={setSelectedAccount}
          />
          <Field className="sm:col-span-2">
            <FieldLabel htmlFor="payment-notes">{t("sales.notes")}</FieldLabel>
            <Textarea
              id="payment-notes"
              value={notes}
              maxLength={500}
              disabled={record.isPending}
              onChange={(event) => setNotes(event.target.value)}
            />
          </Field>
        </FieldGroup>
        <DialogFooter>
          <Button
            variant="outline"
            disabled={record.isPending}
            onClick={onClose}
          >
            {t("common.cancel")}
          </Button>
          <Button
            disabled={record.isPending || invalid || !date || !picker.accountId}
            onClick={() => {
              const { accountId } = picker
              if (!invalid && accountId)
                record.mutate(
                  () =>
                    commands.salesRecordPayment(
                      invoice.summary.id,
                      { date, amount: value, method, reference, notes },
                      accountId,
                      utcOffsetMinutes()
                    ),
                  {
                    onSuccess: (id) => {
                      onClose()
                      void navigate(documentLink("payment", id))
                    },
                  }
                )
            }}
          >
            {record.isPending && <Spinner data-icon="inline-start" />}
            {t("sales.recordPayment")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
