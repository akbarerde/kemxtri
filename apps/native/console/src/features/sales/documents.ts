import { linkOptions } from "@tanstack/react-router"

import type { MessageKey, T } from "@/lib/i18n"
import type {
  SalesKind,
  SalesStatus,
  InvoicePaymentStatus,
} from "@workspace/api-client"

export const documentTypes = {
  quotation: {
    route: "/quotations",
    title: "nav.quotation",
    single: "sales.type.quotation",
    statuses: ["draft", "sent", "accepted", "rejected"],
  },
  order: {
    route: "/sales-orders",
    title: "nav.salesOrder",
    single: "sales.type.order",
    statuses: ["draft", "confirmed", "closed", "cancelled"],
  },
  delivery: {
    route: "/delivery-orders",
    title: "nav.deliveryOrder",
    single: "sales.type.delivery",
    statuses: ["draft", "delivered", "void"],
  },
  invoice: {
    route: "/invoices",
    title: "nav.invoice",
    single: "sales.type.invoice",
    statuses: ["draft", "issued", "void"],
  },
  payment: {
    route: "/payments-received",
    title: "nav.paymentReceived",
    single: "sales.type.payment",
    statuses: ["recorded", "void"],
  },
} as const satisfies Record<
  SalesKind,
  {
    route: string
    title: MessageKey
    single: MessageKey
    statuses: ReadonlyArray<SalesStatus>
  }
>

export function documentLink(kind: SalesKind, id: string) {
  switch (kind) {
    case "quotation":
      return linkOptions({
        to: "/quotations/$quotationId",
        params: { quotationId: id },
      })
    case "order":
      return linkOptions({
        to: "/sales-orders/$orderId",
        params: { orderId: id },
      })
    case "delivery":
      return linkOptions({
        to: "/delivery-orders/$deliveryId",
        params: { deliveryId: id },
      })
    case "invoice":
      return linkOptions({
        to: "/invoices/$invoiceId",
        params: { invoiceId: id },
      })
    case "payment":
      return linkOptions({
        to: "/payments-received/$paymentId",
        params: { paymentId: id },
      })
  }
}

export const paymentStatuses = [
  "unpaid",
  "partlyPaid",
  "paid",
  "overdue",
] as const satisfies ReadonlyArray<InvoicePaymentStatus>

export function statusLabel(t: T, status: SalesStatus | InvoicePaymentStatus) {
  return t(`sales.status.${status}`)
}

export function snapshotLabel(t: T, name: string, deleted: boolean) {
  return deleted ? t("sales.deletedReference", { name }) : name
}

export function utcOffsetMinutes() {
  return -new Date().getTimezoneOffset()
}

export function today() {
  const now = new Date()
  const local = new Date(now.getTime() - now.getTimezoneOffset() * 60_000)
  return local.toISOString().slice(0, 10)
}

export function salesDate(t: T, value: string) {
  // Dates from the DB are calendar days, with no UTC time to shift.
  return t.date(new Date(`${value}T12:00:00`).getTime())
}
