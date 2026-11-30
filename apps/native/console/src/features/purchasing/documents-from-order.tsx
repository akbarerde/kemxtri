import { useEffect, useId, useRef, useState } from "react"
import { useSuspenseQuery } from "@tanstack/react-query"
import { useNavigate } from "@tanstack/react-router"
import { toast } from "sonner"
import { Button } from "@workspace/ui/components/button"
import { Field, FieldGroup, FieldLabel } from "@workspace/ui/components/field"
import { Input } from "@workspace/ui/components/input"
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@workspace/ui/components/table"

import { DocumentJournal } from "@/features/finance/document-journal"
import {
  allowsDecimals,
  formatMoney,
  formatQty,
  inputNumber,
} from "@/features/inventory/format"
import { useT } from "@/lib/i18n"
import type { T } from "@/lib/i18n"
import { api } from "@workspace/api-client"
import type {
  GoodsReceiptDto as GoodsReceiptDto,
  PurchaseBillDto as PurchaseBillDto,
  PurchaseQuantityDto,
} from "@workspace/api-client"
import {
  ConfirmAction,
  DateField,
  DeleteDraftAction,
  Detail,
  DetailsSection,
  DocumentFrame,
  NotesField,
  SupplierDetails,
  Totals,
} from "./document-ui"
import {
  datePlus,
  formatDate,
  goodsReceiptQuery,
  maxRupiah,
  previewAmounts,
  previewLine,
  purchaseBillQuery,
  scaledInput,
  usePurchaseMutation,
} from "./model"
import { PaymentDialog } from "./payment-made"

type OrderChildProps =
  | { kind: "receipt"; doc: GoodsReceiptDto }
  | { kind: "bill"; doc: PurchaseBillDto }

export function GoodsReceiptPage({ id }: { id: string }) {
  const { data: doc } = useSuspenseQuery(goodsReceiptQuery(id))
  return <OrderChild key={id} kind="receipt" doc={doc} />
}

export function PurchaseBillPage({ id }: { id: string }) {
  const { data: doc } = useSuspenseQuery(purchaseBillQuery(id))
  return <OrderChild key={id} kind="bill" doc={doc} />
}

function OrderChild(props: OrderChildProps) {
  return props.doc.summary.status === "draft" ? (
    <EditChild {...props} />
  ) : (
    <ReadChild {...props} />
  )
}

function EditChild(props: OrderChildProps) {
  const t = useT()
  const navigate = useNavigate()
  const mutation = usePurchaseMutation()
  const pending = mutation.isPending
  const { doc, kind } = props
  const bill = props.kind === "bill" ? props.doc : null
  // Saves read the version the server holds now (see the sales editor).
  const version = useRef(doc.version)
  useEffect(() => {
    version.current = doc.version
  }, [doc.version])
  const { id, number, supplier } = doc.summary
  const form = useId()
  const invoiceField = useId()
  const [date, setDate] = useState(doc.summary.date)
  const [notes, setNotes] = useState(doc.notes)
  const [invoiceNumber, setInvoiceNumber] = useState(bill?.invoiceNumber ?? "")
  const [dueDate, setDueDate] = useState(bill?.dueDate ?? "")
  const [quantities, setQuantities] = useState(() =>
    doc.lines.map((line) => inputNumber(line.quantity, t))
  )
  const [dirty, setDirty] = useState(false)
  const set = <TValue,>(write: (value: TValue) => void, value: TValue) => {
    write(value)
    setDirty(true)
  }

  const defaultDue = datePlus(date, supplier.paymentTermsDays)
  const parsed = doc.lines.map((line, i) =>
    quantityMilli(quantities[i], line, t)
  )
  const hasLines = parsed.some((milli) => milli !== null && milli > 0)
  const rate = bill?.amounts.taxRateBp ?? null
  const totals = previewAmounts(
    doc.lines.map((line, i) =>
      previewLine(
        parsed[i] ?? 0,
        Math.round((line.unitPrice ?? 0) * 100),
        line.discountBp
      )
    ),
    rate
  )
  const validAmounts = totals.total <= maxRupiah
  const valid =
    Boolean(date) && validAmounts && parsed.every((value) => value !== null)

  const save = async () => {
    if (!dirty) return
    const lines = doc.lines.map((line, i) => ({
      orderLineId: line.orderLineId,
      quantity: (parsed[i] ?? 0) / 1000,
    }))
    if (bill) {
      await api.savePurchaseBill(id, {
        date,
        notes,
        invoiceNumber,
        dueDate: dueDate || null,
        expectedVersion: version.current,
        lines,
      })
    } else {
      await api.saveGoodsReceipt(id, {
        date,
        notes,
        expectedVersion: version.current,
        lines,
      })
    }
    setDirty(false)
  }

  return (
    <DocumentFrame
      summary={doc.summary}
      actions={
        <>
          <DeleteDraftAction
            number={number}
            pending={pending}
            onConfirm={() =>
              mutation.mutateAsync({
                deleted: true,
                run: async () => {
                  await api.deletePurchasingDraft(kind, id)
                  await navigate({
                    to: kind === "bill" ? "/bills" : "/goods-receipts",
                  })
                },
              })
            }
          />
          <Button
            type="submit"
            form={form}
            variant="outline"
            disabled={!valid || !dirty || pending}
          >
            {t("common.save")}
          </Button>
          <ConfirmAction
            label={t(bill ? "purchasing.post" : "purchasing.receive")}
            description={t(
              bill ? "purchasing.postConfirm" : "purchasing.receiveConfirm"
            )}
            pending={pending}
            disabled={!valid || !hasLines}
            onConfirm={() =>
              mutation.mutateAsync({
                stockChanged: !bill,
                run: async () => {
                  await save()
                  if (bill) await api.postPurchaseBill(id)
                  else await api.receiveGoodsReceipt(id)
                },
              })
            }
          />
        </>
      }
    >
      <form
        id={form}
        className="flex min-w-0 flex-col gap-6"
        onSubmit={(event) => {
          event.preventDefault()
          if (dirty && valid)
            mutation.mutate({
              run: async () => {
                await save()
                toast.success(t("common.saved"))
              },
            })
        }}
      >
        <DetailsSection>
          <dl>
            <SupplierDetails supplier={supplier} />
          </dl>
          <FieldGroup className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
            <DateField
              label={t("purchasing.date")}
              required
              value={date}
              disabled={pending}
              onChange={(value) => {
                if (dueDate === defaultDue)
                  setDueDate(datePlus(value, supplier.paymentTermsDays) ?? "")
                set(setDate, value)
              }}
            />
            {bill && (
              <>
                <DateField
                  label={t("purchasing.dueDate")}
                  value={dueDate}
                  onChange={(value) => set(setDueDate, value)}
                  disabled={pending}
                  hint={
                    !dueDate && defaultDue
                      ? t("purchasing.defaultDueDate", {
                          date: formatDate(defaultDue, t),
                        })
                      : undefined
                  }
                />
                <Field>
                  <FieldLabel htmlFor={invoiceField}>
                    {t("purchasing.invoiceNumber")}
                  </FieldLabel>
                  <Input
                    id={invoiceField}
                    maxLength={60}
                    value={invoiceNumber}
                    aria-describedby={invoiceField + "-hint"}
                    disabled={pending}
                    onChange={(event) =>
                      set(setInvoiceNumber, event.target.value)
                    }
                  />
                  <p
                    className="text-xs text-muted-foreground"
                    id={invoiceField + "-hint"}
                  >
                    {t("purchasing.invoiceBeforePost")}
                  </p>
                </Field>
              </>
            )}
          </FieldGroup>
          <NotesField
            value={notes}
            onChange={(value) => set(setNotes, value)}
            disabled={pending}
          />
        </DetailsSection>
        <ChildLines
          lines={doc.lines}
          bill={Boolean(bill)}
          editor={{
            pending,
            parsed,
            quantities,
            setQuantity: (index, value) => {
              set(
                setQuantities,
                quantities.map((current, i) => (i === index ? value : current))
              )
            },
          }}
        />
        {dirty && !valid && (
          <p role="status" className="text-sm text-destructive">
            {t(
              validAmounts
                ? "purchasing.checkFields"
                : "error.purchasing.amountOverflow"
            )}
          </p>
        )}
        {bill && valid && (
          <div className="rounded-lg border p-4">
            <Totals amounts={dirty ? totals : bill.amounts} />
          </div>
        )}
      </form>
    </DocumentFrame>
  )
}

function ReadChild(props: OrderChildProps) {
  const t = useT()
  const mutation = usePurchaseMutation()
  const { doc } = props
  const bill = props.kind === "bill" ? props.doc : null
  const { status, id, supplier } = doc.summary
  const canVoid = status === "received" || (status === "posted" && !bill?.paid)

  return (
    <DocumentFrame
      summary={doc.summary}
      actions={
        <>
          {canVoid && (
            <ConfirmAction
              label={t(bill ? "purchasing.voidBill" : "purchasing.voidReceipt")}
              description={t(
                bill
                  ? "purchasing.voidBillConfirm"
                  : "purchasing.voidReceiptConfirm"
              )}
              danger
              pending={mutation.isPending}
              onConfirm={() =>
                mutation.mutateAsync({
                  stockChanged: !bill,
                  run: () =>
                    bill ? api.voidPurchaseBill(id) : api.voidGoodsReceipt(id),
                })
              }
            />
          )}
          {bill && status === "posted" && (bill.outstanding ?? 0) > 0 && (
            <PaymentDialog bill={bill} disabled={mutation.isPending} />
          )}
        </>
      }
    >
      <DetailsSection>
        <dl className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
          <SupplierDetails supplier={supplier} />
          <Detail label={t("purchasing.date")}>
            {formatDate(doc.summary.date, t)}
          </Detail>
          {bill && (
            <>
              <Detail label={t("purchasing.dueDate")}>
                {formatDate(bill.dueDate, t)}
              </Detail>
              <Detail label={t("purchasing.invoiceNumber")}>
                {bill.invoiceNumber || "—"}
              </Detail>
            </>
          )}
          {doc.notes && (
            <Detail
              className="sm:col-span-2 xl:col-span-3"
              label={t("purchasing.notes")}
            >
              <span className="whitespace-pre-wrap">{doc.notes}</span>
            </Detail>
          )}
        </dl>
        <DocumentJournal
          source={bill ? "purchase_bill" : "goods_receipt"}
          sourceId={`${doc.orderId}:${id}`}
        />
      </DetailsSection>
      <ChildLines lines={doc.lines} bill={Boolean(bill)} />
      {bill && (
        <div className="rounded-lg border p-4">
          <Totals
            amounts={bill.amounts}
            payment={
              status === "posted"
                ? { paid: bill.paid ?? 0, outstanding: bill.outstanding ?? 0 }
                : undefined
            }
          />
        </div>
      )}
    </DocumentFrame>
  )
}

function quantityMilli(value: string, line: PurchaseQuantityDto, t: T) {
  const decimals = allowsDecimals(line.item.uom)
  const qty = scaledInput(value, t, decimals ? 3 : 0, 1_000_000, true)
  if (qty === null) return null
  const milli = qty * (decimals ? 1 : 1000)
  return milli <= Math.round((line.available ?? 0) * 1000) ? milli : null
}

function ChildLines({
  lines,
  bill,
  editor,
}: {
  lines: Array<PurchaseQuantityDto>
  bill: boolean
  editor?: {
    pending: boolean
    parsed: Array<number | null>
    quantities: Array<string>
    setQuantity: (index: number, value: string) => void
  }
}) {
  const t = useT()
  return (
    <section className="flex min-w-0 flex-col gap-3">
      <h2 className="font-heading text-lg font-medium">
        {t("purchasing.items")}
      </h2>
      <div className="overflow-hidden rounded-lg border">
        <Table>
          <TableHeader className="bg-muted">
            <TableRow>
              <TableHead>{t("purchasing.item")}</TableHead>
              {editor && (
                <TableHead className="text-right">
                  {t("purchasing.remaining")}
                </TableHead>
              )}
              <TableHead className="w-32 text-right">
                {t("purchasing.quantity")}
              </TableHead>
              {bill && (
                <>
                  <TableHead className="text-right">
                    {t("purchasing.unitPrice")}
                  </TableHead>
                  <TableHead className="text-right">
                    {t("purchasing.discount")}
                  </TableHead>
                  <TableHead className="text-right">
                    {t("purchasing.amount")}
                  </TableHead>
                </>
              )}
            </TableRow>
          </TableHeader>
          <TableBody>
            {lines.map((line, i) => {
              const amount =
                editor && editor.parsed[i] !== null
                  ? Number(
                      previewLine(
                        editor.parsed[i],
                        Math.round((line.unitPrice ?? 0) * 100),
                        line.discountBp
                      )
                    ) / 100
                  : line.amount
              return (
                <TableRow key={line.orderLineId}>
                  <TableCell className="min-w-40 whitespace-normal">
                    {line.description}
                    {!line.description.startsWith(line.item.code + " · ") && (
                      <span className="block font-mono text-xs text-muted-foreground">
                        {line.item.code}
                      </span>
                    )}
                  </TableCell>
                  {editor && (
                    <TableCell className="text-right tabular-nums">
                      {formatQty(line.available, t)} {line.item.uom}
                    </TableCell>
                  )}
                  <TableCell className="text-right tabular-nums">
                    {editor ? (
                      <Input
                        aria-label={t("purchasing.quantityFor", {
                          item: line.item.code,
                        })}
                        aria-invalid={editor.parsed[i] === null}
                        inputMode={
                          allowsDecimals(line.item.uom) ? "decimal" : "numeric"
                        }
                        placeholder="0"
                        disabled={editor.pending}
                        value={editor.quantities[i]}
                        onChange={(event) =>
                          editor.setQuantity(i, event.target.value)
                        }
                      />
                    ) : (
                      <>
                        {formatQty(line.quantity, t)} {line.item.uom}
                      </>
                    )}
                  </TableCell>
                  {bill && (
                    <>
                      <TableCell className="text-right tabular-nums">
                        {formatMoney(line.unitPrice, t)}
                      </TableCell>
                      <TableCell className="text-right tabular-nums">
                        {t.number(line.discountBp / 100)}%
                      </TableCell>
                      <TableCell className="text-right tabular-nums">
                        {editor?.parsed[i] === null
                          ? "—"
                          : formatMoney(amount, t)}
                      </TableCell>
                    </>
                  )}
                </TableRow>
              )
            })}
          </TableBody>
        </Table>
      </div>
    </section>
  )
}
