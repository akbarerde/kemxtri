import { useEffect, useId, useRef, useState } from "react"
import { useQuery, useSuspenseQuery } from "@tanstack/react-query"
import { Link, useNavigate } from "@tanstack/react-router"
import { IconPlus, IconPrinter, IconTrash } from "@tabler/icons-react"
import { toast } from "sonner"
import { Button } from "@workspace/ui/components/button"
import { Field, FieldGroup, FieldLabel } from "@workspace/ui/components/field"
import { Input } from "@workspace/ui/components/input"
import { Switch } from "@workspace/ui/components/switch"
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@workspace/ui/components/table"

import {
  allowsDecimals,
  formatMoney,
  formatQty,
  inputNumber,
} from "@/features/inventory/format"
import { inventoryQuery } from "@/features/inventory/queries"
import { useT } from "@/lib/i18n"
import type { T } from "@/lib/i18n"
import { api } from "@workspace/api-client"
import type {
  ItemDto,
  PurchaseItemSnapshot,
  PurchaseOrderDto as PurchaseOrderDto,
  PurchaseOrderInput as PurchaseOrderInput,
  SupplierSnapshot,
} from "@workspace/api-client"
import { commandErrorMessage } from "@/lib/ipc/errors"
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
  documentLink,
  formatDate,
  maxRupiah,
  offsetMinutes,
  previewAmounts,
  previewLine,
  purchaseOrderQuery,
  scaledInput,
  usePurchaseMutation,
} from "./model"
import { PurchaseOrderPrint } from "./purchase-order-print"
import { SupplierPicker } from "./purchase-list"
import { RecordPicker } from "./record-picker"

type DraftLine = {
  id: string
  item: PurchaseItemSnapshot
  description: string
  quantity: string
  unitPrice: string
  discount: string
}

type OrderDraft = {
  supplier: SupplierSnapshot
  date: string
  expectedDate: string
  notes: string
  taxable: boolean
  rate: string
  lines: Array<DraftLine>
}

function toDraft(order: PurchaseOrderDto, t: T): OrderDraft {
  return {
    supplier: order.summary.supplier,
    date: order.summary.date,
    expectedDate: order.expectedDate ?? "",
    notes: order.notes,
    taxable: order.amounts.taxRateBp !== null,
    rate: inputNumber((order.amounts.taxRateBp ?? 1100) / 100, t),
    lines: order.lines.map((line) => ({
      id: line.id,
      item: line.item,
      description: line.description,
      quantity: inputNumber(line.quantity, t),
      unitPrice: inputNumber(line.unitPrice, t),
      discount: inputNumber(line.discountBp / 100, t),
    })),
  }
}

function parseLine(line: DraftLine, t: T) {
  const decimals = allowsDecimals(line.item.uom)
  const qty = scaledInput(line.quantity, t, decimals ? 3 : 0, 1_000_000)
  const price = scaledInput(line.unitPrice, t, 2, maxRupiah, true)
  const discount = scaledInput(line.discount, t, 2, 100, true)
  const quantity = qty === null || qty <= 0 ? null : qty * (decimals ? 1 : 1000)
  const amount =
    quantity === null || price === null || discount === null
      ? null
      : previewLine(quantity, price, discount)
  return { quantity, price, discount, amount }
}

export function PurchaseOrderPage({ id }: { id: string }) {
  const { data: order } = useSuspenseQuery(purchaseOrderQuery(id))
  return order.summary.status === "draft" ? (
    <EditOrder key={id} order={order} />
  ) : (
    <ReadOrder order={order} />
  )
}

function EditOrder({ order }: { order: PurchaseOrderDto }) {
  // Saves read the version the server holds now (see the sales editor).
  const version = useRef(order.version)
  useEffect(() => {
    version.current = order.version
  }, [order.version])
  const t = useT()
  const form = useId()
  const supplierField = useId()
  const taxToggle = useId()
  const taxField = useId()
  const navigate = useNavigate()
  const inventory = useQuery({ ...inventoryQuery, networkMode: "always" })
  const mutation = usePurchaseMutation()
  const pending = mutation.isPending
  const { id, number } = order.summary
  const [draft, setDraft] = useState(() => toDraft(order, t))
  const [dirty, setDirty] = useState(false)
  const update = (patch: Partial<OrderDraft>) => {
    setDraft((current) => ({ ...current, ...patch }))
    setDirty(true)
  }
  const updateLine = (lineId: string, patch: Partial<DraftLine>) =>
    update({
      lines: draft.lines.map((line) =>
        line.id === lineId ? { ...line, ...patch } : line
      ),
    })

  const rate = draft.taxable ? scaledInput(draft.rate, t, 2, 100, true) : null
  const parsed = draft.lines.map((line) => parseLine(line, t))
  const validRate = !draft.taxable || rate !== null
  const amounts = previewAmounts(
    parsed.map((line) => line.amount ?? 0n),
    rate
  )
  const validAmounts = amounts.total <= maxRupiah
  const valid =
    Boolean(draft.date) &&
    validRate &&
    validAmounts &&
    draft.lines.every(
      (line, i) => line.description.trim() && parsed[i].amount !== null
    )
  const save = async () => {
    if (!dirty) return
    const input: PurchaseOrderInput = {
      supplierId: draft.supplier.id,
      date: draft.date,
      expectedDate: draft.expectedDate || null,
      notes: draft.notes,
      taxRateBp: rate,
      expectedVersion: version.current,
      lines: draft.lines.map((line, i) => ({
        itemId: line.item.id,
        description: line.description,
        quantity: (parsed[i].quantity ?? 0) / 1000,
        unitPrice: (parsed[i].price ?? 0) / 100,
        discountBp: parsed[i].discount ?? 0,
      })),
    }
    await api.savePurchaseOrder(id, input)
    setDirty(false)
  }

  const itemOptions = {
    label: t("purchasing.chooseItem"),
    searchLabel: t("purchasing.searchItem"),
    emptyLabel: t("purchasing.noItems"),
    records: inventory.data ?? [],
    loading: inventory.isPending,
    error: inventory.isError ? commandErrorMessage(inventory.error) : undefined,
    unavailable: (
      <Link to="/inventory" className="text-sm underline underline-offset-4">
        {t("purchasing.manageInventory")}
      </Link>
    ),
    disabled: pending,
  }
  const itemFields = (item: ItemDto) => ({
    item,
    description: item.code + " · " + item.name,
  })

  return (
    <DocumentFrame
      summary={order.summary}
      actions={
        <>
          <PrintButton disabled={dirty || !order.lines.length} />
          <DeleteDraftAction
            number={number}
            pending={pending}
            onConfirm={() =>
              mutation.mutateAsync({
                deleted: true,
                run: async () => {
                  await api.deletePurchasingDraft("order", id)
                  await navigate({ to: "/purchase-orders" })
                },
              })
            }
          />
          <Button
            type="submit"
            form={form}
            variant="outline"
            disabled={pending || !dirty || !valid}
          >
            {t("common.save")}
          </Button>
          <ConfirmAction
            label={t("purchasing.send")}
            description={t("purchasing.sendConfirm")}
            pending={pending}
            disabled={!valid || !draft.lines.length}
            onConfirm={() =>
              mutation.mutateAsync({
                run: async () => {
                  await save()
                  await api.sendPurchaseOrder(id)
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
          <FieldGroup className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
            <Field>
              <FieldLabel htmlFor={supplierField}>
                {t("purchasing.supplier")}
              </FieldLabel>
              <SupplierPicker
                id={supplierField}
                supplier={draft.supplier}
                disabled={pending}
                onPick={(supplier) => update({ supplier })}
              />
            </Field>
            <DateField
              label={t("purchasing.date")}
              value={draft.date}
              onChange={(date) => update({ date })}
              required
              disabled={pending}
            />
            <DateField
              label={t("purchasing.expectedDate")}
              value={draft.expectedDate}
              onChange={(expectedDate) => update({ expectedDate })}
              disabled={pending}
            />
          </FieldGroup>
          <NotesField
            value={draft.notes}
            onChange={(notes) => update({ notes })}
            disabled={pending}
          />
        </DetailsSection>

        <section
          className="flex min-w-0 flex-col gap-3"
          aria-label={t("purchasing.items")}
        >
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h2 className="font-heading text-lg font-medium">
              {t("purchasing.items")}
            </h2>
            <RecordPicker
              {...itemOptions}
              trigger={
                <>
                  <IconPlus data-icon="inline-start" />
                  {t("purchasing.addItem")}
                </>
              }
              onPick={(item) =>
                update({
                  lines: [
                    ...draft.lines,
                    {
                      id: crypto.randomUUID(),
                      ...itemFields(item),
                      quantity: "1",
                      unitPrice: "",
                      discount: "",
                    },
                  ],
                })
              }
            />
          </div>
          {!draft.lines.length ? (
            <p className="rounded-lg border p-4 text-sm text-muted-foreground">
              {t("purchasing.noLines")}
            </p>
          ) : (
            <div className="overflow-hidden rounded-lg border">
              <Table className="min-w-176">
                <TableHeader className="bg-muted">
                  <TableRow>
                    <TableHead className="w-52">
                      {t("purchasing.item")}
                    </TableHead>
                    <TableHead>{t("common.description")}</TableHead>
                    <TableHead className="w-28">
                      {t("purchasing.quantity")}
                    </TableHead>
                    <TableHead className="w-28">
                      {t("purchasing.unitPrice")}
                    </TableHead>
                    <TableHead className="w-24">
                      {t("purchasing.discount")}
                    </TableHead>
                    <TableHead className="w-28 text-right">
                      {t("purchasing.amount")}
                    </TableHead>
                    <TableHead>
                      <span className="sr-only">{t("common.delete")}</span>
                    </TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {draft.lines.map((line, i) => {
                    const { item } = line
                    const { quantity, price, discount, amount } = parsed[i]
                    return (
                      <TableRow key={line.id}>
                        <TableCell className="max-w-52">
                          <div className="flex min-w-0 flex-col items-start gap-1">
                            <RecordPicker
                              {...itemOptions}
                              selected={item.id}
                              trigger={
                                <span className="truncate">
                                  {item.code} · {item.name}
                                </span>
                              }
                              onPick={(next) =>
                                updateLine(line.id, itemFields(next))
                              }
                            />
                            <span className="text-xs text-muted-foreground">
                              {item.uom}
                            </span>
                          </div>
                        </TableCell>
                        <TableCell>
                          <Input
                            aria-label={t("purchasing.descriptionFor", {
                              item: item.code,
                            })}
                            aria-invalid={!line.description.trim()}
                            value={line.description}
                            maxLength={160}
                            onChange={(event) =>
                              updateLine(line.id, {
                                description: event.target.value,
                              })
                            }
                            disabled={pending}
                          />
                        </TableCell>
                        <TableCell>
                          <Input
                            aria-label={t("purchasing.quantityFor", {
                              item: item.code,
                            })}
                            aria-invalid={quantity === null}
                            inputMode={
                              allowsDecimals(item.uom) ? "decimal" : "numeric"
                            }
                            value={line.quantity}
                            onChange={(event) =>
                              updateLine(line.id, {
                                quantity: event.target.value,
                              })
                            }
                            disabled={pending}
                          />
                        </TableCell>
                        <TableCell>
                          <Input
                            aria-label={t("purchasing.priceFor", {
                              item: item.code,
                            })}
                            aria-invalid={price === null}
                            inputMode="decimal"
                            value={line.unitPrice}
                            placeholder="0"
                            onChange={(event) =>
                              updateLine(line.id, {
                                unitPrice: event.target.value,
                              })
                            }
                            disabled={pending}
                          />
                        </TableCell>
                        <TableCell>
                          <Input
                            aria-label={t("purchasing.discountFor", {
                              item: item.code,
                            })}
                            aria-invalid={discount === null}
                            inputMode="decimal"
                            value={line.discount}
                            placeholder="0"
                            onChange={(event) =>
                              updateLine(line.id, {
                                discount: event.target.value,
                              })
                            }
                            disabled={pending}
                          />
                        </TableCell>
                        <TableCell className="text-right tabular-nums">
                          {amount === null
                            ? "—"
                            : formatMoney(Number(amount) / 100, t)}
                        </TableCell>
                        <TableCell className="text-right">
                          <Button
                            type="button"
                            size="icon-sm"
                            variant="ghost"
                            aria-label={t("purchasing.removeItem", {
                              item: item.code,
                            })}
                            disabled={pending}
                            onClick={() =>
                              update({
                                lines: draft.lines.filter(
                                  (row) => row.id !== line.id
                                ),
                              })
                            }
                          >
                            <IconTrash />
                          </Button>
                        </TableCell>
                      </TableRow>
                    )
                  })}
                </TableBody>
              </Table>
            </div>
          )}
          {dirty && !valid && (
            <p role="status" className="text-sm text-destructive">
              {t(
                validAmounts
                  ? "purchasing.checkFields"
                  : "error.purchasing.amountOverflow"
              )}
            </p>
          )}
        </section>

        <div className="flex flex-wrap items-start justify-between gap-4 rounded-lg border p-4">
          <FieldGroup className="w-auto gap-3">
            <Field orientation="horizontal">
              <Switch
                id={taxToggle}
                aria-label={t("purchasing.tax")}
                checked={draft.taxable}
                onCheckedChange={(taxable) => update({ taxable })}
                disabled={pending}
              />
              <FieldLabel htmlFor={taxToggle}>{t("purchasing.tax")}</FieldLabel>
            </Field>
            {draft.taxable && (
              <Field data-invalid={!validRate} className="w-32">
                <FieldLabel htmlFor={taxField}>
                  {t("purchasing.taxRate")}
                </FieldLabel>
                <Input
                  id={taxField}
                  inputMode="decimal"
                  value={draft.rate}
                  onChange={(event) => update({ rate: event.target.value })}
                  placeholder="0"
                  aria-invalid={!validRate}
                  disabled={pending}
                />
              </Field>
            )}
          </FieldGroup>
          {valid && <Totals amounts={dirty ? amounts : order.amounts} />}
        </div>
      </form>
      <PurchaseOrderPrint order={order} />
    </DocumentFrame>
  )
}

function ReadOrder({ order }: { order: PurchaseOrderDto }) {
  const t = useT()
  const navigate = useNavigate()
  const mutation = usePurchaseMutation()
  const { id, status } = order.summary
  const pending = mutation.isPending
  const sent = status === "sent"
  const canReceive =
    sent &&
    order.lines.some((line) => (line.received ?? 0) < (line.quantity ?? 0))
  const canBill =
    sent &&
    order.lines.some((line) => (line.billed ?? 0) < (line.quantity ?? 0))
  const canCancel =
    sent && order.lines.every((line) => !line.received && !line.billed)

  return (
    <DocumentFrame
      summary={order.summary}
      actions={
        <>
          <PrintButton />
          {canCancel && (
            <ConfirmAction
              label={t("purchasing.cancelOrder")}
              description={t("purchasing.cancelConfirm")}
              pending={pending}
              danger
              onConfirm={() =>
                mutation.mutateAsync({
                  run: () => api.cancelPurchaseOrder(id),
                })
              }
            />
          )}
          {canReceive && (
            <Button
              disabled={pending}
              onClick={() =>
                mutation.mutate({
                  run: async () => {
                    const receipt = await api.createGoodsReceipt(
                      id,
                      offsetMinutes()
                    )
                    await navigate(documentLink("receipt", receipt.summary.id))
                  },
                })
              }
            >
              {t("purchasing.newReceipt")}
            </Button>
          )}
          {canBill && (
            <Button
              variant={canReceive ? "outline" : "default"}
              disabled={pending}
              onClick={() =>
                mutation.mutate({
                  run: async () => {
                    const bill = await api.createPurchaseBill(
                      id,
                      offsetMinutes()
                    )
                    await navigate(documentLink("bill", bill.summary.id))
                  },
                })
              }
            >
              {t("purchasing.newBill")}
            </Button>
          )}
        </>
      }
    >
      <DetailsSection>
        <dl className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
          <SupplierDetails supplier={order.summary.supplier} />
          <Detail label={t("purchasing.date")}>
            {formatDate(order.summary.date, t)}
          </Detail>
          <Detail label={t("purchasing.expectedDate")}>
            {formatDate(order.expectedDate, t)}
          </Detail>
          {order.notes && (
            <Detail
              className="sm:col-span-2 xl:col-span-3"
              label={t("purchasing.notes")}
            >
              <span className="whitespace-pre-wrap">{order.notes}</span>
            </Detail>
          )}
        </dl>
      </DetailsSection>
      <section className="flex min-w-0 flex-col gap-3">
        <h2 className="font-heading text-lg font-medium">
          {t("purchasing.items")}
        </h2>
        <div className="overflow-hidden rounded-lg border">
          <Table>
            <TableHeader className="bg-muted">
              <TableRow>
                <TableHead>{t("purchasing.item")}</TableHead>
                <TableHead className="text-right">
                  {t("purchasing.quantity")}
                </TableHead>
                <TableHead className="text-right">
                  {t("purchasing.received")}
                </TableHead>
                <TableHead className="text-right">
                  {t("purchasing.billed")}
                </TableHead>
                <TableHead className="text-right">
                  {t("purchasing.unitPrice")}
                </TableHead>
                <TableHead className="text-right">
                  {t("purchasing.discount")}
                </TableHead>
                <TableHead className="text-right">
                  {t("purchasing.amount")}
                </TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {order.lines.map((line) => (
                <TableRow key={line.id}>
                  <TableCell className="min-w-40 whitespace-normal">
                    {line.description}
                    {!line.description.startsWith(line.item.code + " · ") && (
                      <span className="block font-mono text-xs text-muted-foreground">
                        {line.item.code}
                      </span>
                    )}
                  </TableCell>
                  <TableCell className="text-right tabular-nums">
                    {formatQty(line.quantity, t)} {line.item.uom}
                  </TableCell>
                  <TableCell className="text-right tabular-nums">
                    {formatQty(line.received, t)}
                  </TableCell>
                  <TableCell className="text-right tabular-nums">
                    {formatQty(line.billed, t)}
                  </TableCell>
                  <TableCell className="text-right tabular-nums">
                    {formatMoney(line.unitPrice, t)}
                  </TableCell>
                  <TableCell className="text-right tabular-nums">
                    {t.number(line.discountBp / 100)}%
                  </TableCell>
                  <TableCell className="text-right tabular-nums">
                    {formatMoney(line.amount, t)}
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </div>
        <div className="rounded-lg border p-4">
          <Totals amounts={order.amounts} />
        </div>
      </section>
      <PurchaseOrderPrint order={order} />
    </DocumentFrame>
  )
}

function PrintButton({ disabled }: { disabled?: boolean }) {
  const t = useT()
  return (
    <Button
      variant="outline"
      disabled={disabled}
      onClick={() => window.print()}
    >
      <IconPrinter data-icon="inline-start" />
      {t("purchasing.print")}
    </Button>
  )
}
