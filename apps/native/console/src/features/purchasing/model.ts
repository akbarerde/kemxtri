import {
  queryOptions,
  useMutation,
  useQueryClient,
} from "@tanstack/react-query"
import { toast } from "sonner"

import { parseNumber } from "@/features/inventory/format"
import type { T } from "@/lib/i18n"
import { commands } from "@/lib/ipc/bindings"
import type { PurchaseKind } from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"

const pages = {
  order: {
    list: "/purchase-orders",
    document: "/purchase-orders/$id",
    label: "nav.purchaseOrder",
    singular: "purchasing.order",
  },
  receipt: {
    list: "/goods-receipts",
    document: "/goods-receipts/$id",
    label: "nav.goodsReceipt",
    singular: "purchasing.receipt",
  },
  bill: {
    list: "/bills",
    document: "/bills/$id",
    label: "nav.bill",
    singular: "purchasing.bill",
  },
  payment: {
    list: "/payments-made",
    document: "/payments-made/$id",
    label: "nav.paymentMade",
    singular: "purchasing.payment",
  },
} as const

export function purchasePage(kind: PurchaseKind) {
  return pages[kind]
}

export function documentLink(kind: PurchaseKind, id: string) {
  return { to: pages[kind].document, params: { id } }
}

export function offsetMinutes() {
  return -new Date().getTimezoneOffset()
}

export function localDate() {
  const now = new Date()
  return new Date(now.getTime() - now.getTimezoneOffset() * 60_000)
    .toISOString()
    .slice(0, 10)
}

export function formatDate(date: string | null, t: T) {
  return date ? t.date(new Date(date + "T12:00:00").getTime()) : "—"
}

export function datePlus(date: string, days: number) {
  if (!date) return null
  const due = new Date(Date.parse(date) + days * 86_400_000)
  return due.getUTCFullYear() <= 9999 ? due.toISOString().slice(0, 10) : null
}

const key = ["purchasing"] as const
const networkMode = "always"

export function purchaseListQuery(kind: PurchaseKind) {
  return queryOptions({
    networkMode,
    queryKey: [...key, "list", kind, localDate()],
    queryFn: () => commands.listPurchasingDocuments(kind, offsetMinutes()),
  })
}

export function purchaseRelatedQuery(kind: PurchaseKind, id: string) {
  return queryOptions({
    networkMode,
    queryKey: [...key, "related", kind, id, localDate()],
    queryFn: () =>
      commands.relatedPurchasingDocuments(kind, id, offsetMinutes()),
  })
}

export const purchaseOrderQuery = (id: string) =>
  queryOptions({
    networkMode,
    queryKey: [...key, "order", id],
    queryFn: () => commands.getPurchaseOrder(id),
  })

export const goodsReceiptQuery = (id: string) =>
  queryOptions({
    networkMode,
    queryKey: [...key, "receipt", id],
    queryFn: () => commands.getGoodsReceipt(id),
  })

export const purchaseBillQuery = (id: string) =>
  queryOptions({
    networkMode,
    queryKey: [...key, "bill", id, localDate()],
    queryFn: () => commands.getPurchaseBill(id, offsetMinutes()),
  })

export const paymentMadeQuery = (id: string) =>
  queryOptions({
    networkMode,
    queryKey: [...key, "payment", id],
    queryFn: () => commands.getPaymentMade(id),
  })

export function usePurchaseMutation() {
  const client = useQueryClient()
  return useMutation({
    networkMode,
    mutationFn: async ({
      run,
      stockChanged,
      deleted,
    }: {
      run: () => Promise<unknown>
      stockChanged?: boolean
      deleted?: boolean
    }) => {
      try {
        await run()
      } finally {
        // A draft save can succeed even if the next status action is refused.
        await Promise.all([
          client.invalidateQueries({
            queryKey: key,
            refetchType: deleted ? "none" : "active",
          }),
          stockChanged
            ? client.invalidateQueries({ queryKey: ["inventory"] })
            : undefined,
        ])
      }
    },
    onSuccess: () => client.invalidateQueries({ queryKey: ["finance"] }),
    onError: (error) => toast.error(commandErrorMessage(error)),
  })
}

export function scaledInput(
  value: string,
  t: T,
  decimals: number,
  max: number,
  emptyIsZero = false
) {
  const n = parseNumber(value, t, emptyIsZero)
  if (n === null || n < 0 || n > max) return null
  const scaled = n * 10 ** decimals
  const whole = Math.round(scaled)
  const noise = Math.min(0.25, Math.max(1, scaled) * Number.EPSILON * 2)
  return Math.abs(scaled - whole) <= noise ? whole : null
}

export const maxRupiah = 1e13

export function previewLine(milli: number, sen: number, discountBp: number) {
  const numerator = BigInt(milli) * BigInt(sen) * BigInt(10_000 - discountBp)
  return (numerator + 5_000_000n) / 10_000_000n
}

export function previewAmounts(lines: Array<bigint>, rate: number | null) {
  const subtotal = lines.reduce((sum, line) => sum + line, 0n)
  const tax = (subtotal * BigInt(rate ?? 0) + 5_000n) / 10_000n
  return {
    subtotal: Number(subtotal) / 100,
    taxRateBp: rate,
    tax: Number(tax) / 100,
    total: Number(subtotal + tax) / 100,
  }
}
