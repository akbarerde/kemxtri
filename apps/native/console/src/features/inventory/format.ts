import type { ItemDto } from "@/lib/ipc/bindings"
import type { T } from "@/lib/i18n"

/** Whether quantities in `uom` may have up to 3 decimals (else whole). */
export const allowsDecimals = (uom: string) => ["m", "l", "kg"].includes(uom)

/** A quantity in the UI language, up to 3 decimals. */
export const formatQty = (value: number | null | undefined, t: T) =>
  t.number(value ?? 0, { maximumFractionDigits: 3 })

/** Rupiah in the UI language: whole amounts plain, others with 2 decimals. */
export function formatMoney(value: number | null, t: T) {
  const amount = Math.abs(value ?? 0)
  const digits = Number.isInteger(amount) ? t.count(amount) : t.fixed(amount, 2)
  return `${(value ?? 0) < 0 ? "−" : ""}Rp ${digits}`
}

export type StockStatus = "out" | "low" | "in"

/**
 * Out of stock when nothing is available (reservations count), low when
 * available is at or below the item's minimum, else in stock.
 */
export function stockStatus(item: ItemDto): StockStatus {
  const available = item.available ?? 0
  const min = item.minStock ?? 0
  if (available <= 0) return "out"
  if (min > 0 && available <= min) return "low"
  return "in"
}

/** The decimal separator of the UI language ("." or ","). */
export const decimalSeparator = (t: T) => t.number(1.5).charAt(1)

/**
 * A typed number in the UI language: its decimal separator, with the
 * other separator (and spaces) taken as thousands grouping. `null` when it
 * isn't a number; an empty text is 0 when `emptyIsZero`.
 */
export function parseNumber(
  text: string,
  t: T,
  emptyIsZero = false
): number | null {
  const trimmed = text.trim()
  if (trimmed === "") return emptyIsZero ? 0 : null
  const decimal = decimalSeparator(t)
  const group = decimal === "," ? "." : ","
  const normalized = trimmed
    .replace(/[\s\u00a0\u202f]/g, "")
    .split(group)
    .join("")
    .replace(decimal, ".")
  if (!/^\d+(\.\d+)?$/.test(normalized)) return null
  return Number(normalized)
}

/** `value` as the inputs show it: the UI's decimal separator, no grouping. */
export const inputNumber = (value: number | null | undefined, t: T) =>
  value === null || value === undefined || value === 0
    ? ""
    : String(value).replace(".", decimalSeparator(t))
