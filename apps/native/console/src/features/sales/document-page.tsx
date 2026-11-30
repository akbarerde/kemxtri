import { useEffect, useRef, useState } from "react"
import { useQueryClient, useSuspenseQuery } from "@tanstack/react-query"
import { useNavigate } from "@tanstack/react-router"
import { toast } from "sonner"
import {
  AlertDialog,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@workspace/ui/components/alert-dialog"
import { Button } from "@workspace/ui/components/button"
import { Field, FieldLabel } from "@workspace/ui/components/field"
import { Input } from "@workspace/ui/components/input"
import { Spinner } from "@workspace/ui/components/spinner"
import { Switch } from "@workspace/ui/components/switch"
import { Textarea } from "@workspace/ui/components/textarea"
import { cn } from "@workspace/ui/lib/utils"

import { useT } from "@/lib/i18n"
import type { MessageKey } from "@/lib/i18n"
import { api } from "@workspace/api-client"
import type {
  SalesDocumentDto as SalesDocumentDto,
  SalesKind,
} from "@workspace/api-client"

import { parseQuantity, parseRate } from "./amounts"
import { documentLink, documentTypes, utcOffsetMinutes } from "./documents"
import { DocumentDetails } from "./document-details"
import { DocumentHeader } from "./document-header"
import {
  availableQuantity,
  draftPreview,
  initialDraft,
  lineInput,
} from "./draft-data"
import type { Draft } from "./draft-data"
import { LinesEditor, ReadOnlyLines } from "./lines-editor"
import { PaymentDialog } from "./payment-dialog"
import { DocumentJournal } from "@/features/finance/document-journal"
import { SalesPrint, canPrint } from "./print/sales-print"
import { salesDocumentQuery, useSalesMutation } from "./queries"
import { RelatedDocuments } from "./related-documents"
import { SalesTotals } from "./totals"

const finalization = {
  quotation: "sales.send",
  order: "sales.confirmOrder",
  delivery: "sales.deliver",
  invoice: "sales.issueInvoice",
} as const

interface Confirmation {
  action: MessageKey
  explanation: MessageKey
  run: () => Promise<unknown>
  destructive?: boolean
  deleted?: boolean
}

export function DocumentPage({ kind, id }: { kind: SalesKind; id: string }) {
  const { data } = useSuspenseQuery(salesDocumentQuery(kind, id))
  return <DocumentEditor key={`${id}:${data.summary.status}`} document={data} />
}

function DocumentEditor({ document }: { document: SalesDocumentDto }) {
  // A confirmation can outlive the render it was made in: saves read the
  // version the server holds now, not the one this render loaded.
  const version = useRef(document.version)
  useEffect(() => {
    version.current = document.version
  }, [document.version])
  const t = useT()
  const navigate = useNavigate()
  const queryClient = useQueryClient()
  const { id, kind, status, total, number } = document.summary
  const [draft, setDraft] = useState(() => initialDraft(document, t))
  const [dirty, setDirty] = useState(false)
  const [confirm, setConfirm] = useState<Confirmation | null>(null)
  const [payment, setPayment] = useState(false)
  const change = useSalesMutation<unknown>()
  const create = useSalesMutation<string>()
  const editing = status === "draft" && kind !== "payment"
  const busy = change.isPending || create.isPending
  const taxRate = draft.taxEnabled ? parseRate(draft.taxRate, t) : null
  const preview = editing ? draftPreview(document, draft, t) : null
  const amounts = editing
    ? preview
    : { subtotal: document.subtotal, tax: document.tax, total }

  function update(patch: Partial<Draft>) {
    setDirty(true)
    setDraft((previous) => ({ ...previous, ...patch }))
  }

  async function saveDraft() {
    if (!draft.date) throw new Error(t("error.sales.date"))
    if (draft.taxEnabled && taxRate === null)
      throw new Error(t("error.sales.rate"))
    const common = {
      date: draft.date,
      notes: draft.notes,
      taxRateBp: taxRate,
      expectedVersion: version.current,
    }
    if (kind === "delivery" || kind === "invoice") {
      if (kind === "invoice" && !draft.dueDate)
        throw new Error(t("error.sales.date"))
      const lines = document.progress.map((row, index) => {
        const orderLineId = row.line.id
        const quantity = parseQuantity(
          draft.quantities[orderLineId] ?? "",
          t,
          true
        )
        if (quantity === null)
          throw new Error(t("sales.invalidLine", { position: index + 1 }))
        if (quantity > availableQuantity(kind, row)) {
          throw new Error(
            t("error.sales.overQuantity", { line: row.line.description })
          )
        }
        return { orderLineId, quantity }
      })
      const input = {
        ...common,
        dueDate: kind === "invoice" ? draft.dueDate : null,
        lines,
      }
      if (kind === "delivery") await api.salesSaveDelivery(id, input)
      else await api.salesSaveInvoice(id, input)
    } else if (kind === "quotation" || kind === "order") {
      const lines = draft.lines.map((line, index) => {
        const position = index + 1
        const input = lineInput(line, t)
        if (!input) throw new Error(t("sales.invalidLine", { position }))
        if (!input.description)
          throw new Error(t("sales.descriptionError", { position }))
        return input
      })
      const input = {
        ...common,
        validUntil: kind === "quotation" ? draft.validUntil || null : null,
        lines,
      }
      if (kind === "quotation")
        await api.salesSaveQuotation(id, draft.customer.id, input)
      else
        await api.salesSaveOrder(
          id,
          draft.customer.id,
          draft.projectId || null,
          input
        )
    }
  }

  async function saveAndReloadDraft() {
    await saveDraft()
    const saved = await queryClient.fetchQuery(salesDocumentQuery(kind, id))
    setDraft(initialDraft(saved, t))
    setDirty(false)
  }

  function createFrom(target: "order" | "delivery" | "invoice") {
    create.mutate(() => api.salesCreateFrom(target, id, utcOffsetMinutes()), {
      onSuccess: (createdId) => {
        void navigate(documentLink(target, createdId))
      },
    })
  }

  function confirmAction(
    action: MessageKey,
    explanation: MessageKey,
    run: Confirmation["run"],
    destructive = false
  ) {
    setConfirm({ action, explanation, run, destructive })
  }

  return (
    <div className="flex min-w-0 flex-1 flex-col gap-6 p-4 lg:p-6">
      <DocumentHeader summary={document.summary}>
        {canPrint(kind) && (
          <SalesPrint record={document} busy={busy} dirty={editing && dirty} />
        )}
        {editing && (
          <>
            <Button
              size="sm"
              variant="ghost"
              className="text-destructive"
              disabled={busy}
              onClick={() =>
                setConfirm({
                  action: "common.delete",
                  explanation: "sales.deleteConfirmation",
                  run: () => api.salesDeleteDraft(kind, id),
                  destructive: true,
                  deleted: true,
                })
              }
            >
              {t("common.delete")}
            </Button>
            <Button
              size="sm"
              variant="outline"
              disabled={busy}
              onClick={() =>
                change.mutate(saveAndReloadDraft, {
                  onSuccess: () => {
                    toast.success(t("common.saved"))
                  },
                })
              }
            >
              {t("sales.saveDraft")}
            </Button>
            <Button
              size="sm"
              disabled={busy}
              onClick={() =>
                confirmAction(
                  finalization[kind],
                  "sales.finalizeConfirmation",
                  async () => {
                    await saveDraft()
                    await api.salesFinalize(kind, id)
                  }
                )
              }
            >
              {t(finalization[kind])}
            </Button>
          </>
        )}
        {kind === "quotation" && status === "sent" && (
          <>
            <Button
              size="sm"
              variant="outline"
              disabled={busy}
              onClick={() =>
                confirmAction(
                  "sales.reject",
                  "sales.rejectConfirmation",
                  () => api.salesRejectQuotation(id),
                  true
                )
              }
            >
              {t("sales.reject")}
            </Button>
            <Button
              size="sm"
              disabled={busy}
              onClick={() =>
                confirmAction("sales.accept", "sales.acceptConfirmation", () =>
                  api.salesAcceptQuotation(id)
                )
              }
            >
              {t("sales.accept")}
            </Button>
          </>
        )}
        {kind === "quotation" &&
          status === "accepted" &&
          !document.related.some((item) => item.kind === "order") && (
            <Button
              size="sm"
              disabled={busy}
              onClick={() => createFrom("order")}
            >
              {t("sales.createFromQuotation")}
            </Button>
          )}
        {kind === "order" && status === "confirmed" && (
          <>
            {document.progress.every(
              (row) => row.delivered === 0 && row.invoiced === 0
            ) && (
              <Button
                size="sm"
                variant="outline"
                disabled={busy}
                onClick={() =>
                  confirmAction(
                    "sales.cancelOrder",
                    "sales.cancelConfirmation",
                    () => api.salesCancelOrder(id),
                    true
                  )
                }
              >
                {t("sales.cancelOrder")}
              </Button>
            )}
            {document.progress.some(
              (row) => row.delivered < row.line.quantity
            ) && (
              <Button
                size="sm"
                disabled={busy}
                onClick={() => createFrom("delivery")}
              >
                {t("sales.newDelivery")}
              </Button>
            )}
            {document.progress.some(
              (row) => row.invoiced < row.line.quantity
            ) && (
              <Button
                size="sm"
                variant="outline"
                disabled={busy}
                onClick={() => createFrom("invoice")}
              >
                {t("sales.newInvoice")}
              </Button>
            )}
          </>
        )}
        {kind === "delivery" && status === "delivered" && (
          <Button
            size="sm"
            variant="outline"
            disabled={busy}
            onClick={() =>
              confirmAction(
                "sales.void",
                "sales.voidDeliveryConfirmation",
                () => api.salesVoidDelivery(id),
                true
              )
            }
          >
            {t("sales.void")}
          </Button>
        )}
        {kind === "invoice" && status === "issued" && (
          <>
            {document.paid === 0 && (
              <Button
                size="sm"
                variant="outline"
                disabled={busy}
                onClick={() =>
                  confirmAction(
                    "sales.void",
                    "sales.voidInvoiceConfirmation",
                    () => api.salesVoidInvoice(id),
                    true
                  )
                }
              >
                {t("sales.void")}
              </Button>
            )}
            {(document.outstanding ?? 0) > 0 && (
              <Button
                size="sm"
                disabled={busy}
                onClick={() => setPayment(true)}
              >
                {t("sales.recordPayment")}
              </Button>
            )}
          </>
        )}
        {kind === "payment" && status === "recorded" && (
          <Button
            size="sm"
            variant="outline"
            disabled={busy}
            onClick={() =>
              confirmAction(
                "sales.void",
                "sales.voidPaymentConfirmation",
                () => api.salesVoidPayment(id),
                true
              )
            }
          >
            {t("sales.void")}
          </Button>
        )}
        {busy && <Spinner aria-label={t("sales.saving")} />}
      </DocumentHeader>

      <div
        className={cn(
          "grid min-w-0 items-start gap-4",
          document.related.length > 0 &&
            "xl:grid-cols-[minmax(0,1fr)_minmax(16rem,21rem)]"
        )}
      >
        <div className="flex min-w-0 flex-col gap-3">
          <DocumentDetails
            document={document}
            draft={editing ? draft : null}
            busy={busy}
            onChange={update}
          />
          {!editing && (kind === "invoice" || kind === "payment") && (
            <DocumentJournal
              source={kind === "invoice" ? "sales_invoice" : "sales_payment"}
              sourceId={id}
              cashSide={kind === "payment" ? "debit" : undefined}
            />
          )}
        </div>
        <RelatedDocuments related={document.related} />
      </div>
      {kind !== "payment" &&
        (editing ? (
          <LinesEditor
            document={document}
            draft={draft}
            disabled={busy}
            onChange={update}
          />
        ) : (
          <ReadOnlyLines document={document} />
        ))}
      <div className="grid min-w-0 items-start gap-6 md:grid-cols-[minmax(0,1fr)_minmax(16rem,22rem)]">
        <div>
          {editing ? (
            <Field className="max-w-xl">
              <FieldLabel htmlFor="sales-notes">{t("sales.notes")}</FieldLabel>
              <Textarea
                id="sales-notes"
                maxLength={500}
                value={draft.notes}
                disabled={busy}
                onChange={(event) => update({ notes: event.target.value })}
              />
            </Field>
          ) : (
            document.notes && (
              <section className="flex flex-col gap-2">
                <h2 className="font-heading text-base font-medium">
                  {t("sales.notes")}
                </h2>
                <p className="text-sm wrap-anywhere whitespace-pre-line text-muted-foreground">
                  {document.notes}
                </p>
              </section>
            )
          )}
        </div>
        <div className="flex min-w-0 flex-col gap-4 rounded-xl border bg-card p-4">
          {editing && (
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="flex items-center gap-2">
                <Switch
                  id="sales-tax-enabled"
                  checked={draft.taxEnabled}
                  disabled={busy}
                  onCheckedChange={(taxEnabled) => update({ taxEnabled })}
                />
                <FieldLabel htmlFor="sales-tax-enabled">
                  {t("sales.tax")}
                </FieldLabel>
              </div>
              {draft.taxEnabled && (
                <Input
                  value={draft.taxRate}
                  aria-label={t("sales.taxPercent")}
                  inputMode="decimal"
                  disabled={busy}
                  className="w-24 text-right tabular-nums"
                  aria-invalid={taxRate === null || undefined}
                  onChange={(event) => update({ taxRate: event.target.value })}
                />
              )}
            </div>
          )}
          <SalesTotals
            amounts={amounts}
            showTax={editing ? draft.taxEnabled : document.taxRateBp !== null}
            taxRate={editing ? taxRate : document.taxRateBp}
            balance={
              kind === "invoice" && status === "issued"
                ? { paid: document.paid, outstanding: document.outstanding }
                : undefined
            }
            payment={kind === "payment"}
          />
        </div>
      </div>

      {confirm && (
        <AlertDialog
          open
          onOpenChange={(open) => {
            if (!open && !busy) setConfirm(null)
          }}
        >
          <AlertDialogContent>
            <AlertDialogHeader>
              <AlertDialogTitle>
                {t("sales.actionTitle", { action: t(confirm.action), number })}
              </AlertDialogTitle>
              <AlertDialogDescription>
                {t(confirm.explanation)}
              </AlertDialogDescription>
            </AlertDialogHeader>
            <AlertDialogFooter>
              <AlertDialogCancel disabled={busy}>
                {t("common.cancel")}
              </AlertDialogCancel>
              <Button
                variant={confirm.destructive ? "destructive" : "default"}
                disabled={busy}
                onClick={() =>
                  change.mutate(confirm.run, {
                    onSuccess: () => {
                      setConfirm(null)
                      if (confirm.deleted)
                        void navigate({
                          to: documentTypes[kind].route,
                          replace: true,
                        })
                    },
                  })
                }
              >
                {change.isPending && <Spinner data-icon="inline-start" />}
                {t(confirm.action)}
              </Button>
            </AlertDialogFooter>
          </AlertDialogContent>
        </AlertDialog>
      )}
      {payment && (
        <PaymentDialog invoice={document} onClose={() => setPayment(false)} />
      )}
    </div>
  )
}
