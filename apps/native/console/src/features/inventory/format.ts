import type { ItemDto } from "@workspace/api-client"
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

const DIGITS = /^\d+$/
const LEAD_GROUP = /^\d{1,3}$/
const GROUP = /^\d{3}$/

/**
 * A typed number in the UI language: its decimal separator, and the other
 * separator only as thousands grouping in groups of three ("1.250,5" in
 * Indonesian, "1,250.5" in English; spaces group too). Anything else, such
 * as "0.5" in Indonesian, is refused (`null`) rather than misread. An empty
 * text is 0 when `emptyIsZero`.
 */
export function parseNumber(
  text: string,
  t: T,
  emptyIsZero = false
): number | null {
  const trimmed = text.trim().replace(/[\u00a0\u202f ]/g, "")
  if (trimmed === "") return emptyIsZero ? 0 : null
  const decimal = decimalSeparator(t)
  const group = decimal === "," ? "." : ","
  const parts = trimmed.split(decimal)
  if (parts.length > 2) return null
  const [whole, fraction] = [parts[0], parts.length === 2 ? parts[1] : null]
  const plain = DIGITS.test(whole)
  const grouped = whole.split(group)
  const isGrouped =
    grouped.length > 1 &&
    LEAD_GROUP.test(grouped[0]) &&
    grouped.slice(1).every((part) => GROUP.test(part))
  if (!plain && !isGrouped) return null
  if (fraction !== null && !DIGITS.test(fraction)) return null
  return Number(`${grouped.join("")}${fraction === null ? "" : `.${fraction}`}`)
}

/** `value` as the inputs show it: the UI's decimal separator, no grouping. */
export const inputNumber = (value: number | null | undefined, t: T) =>
  value === null || value === undefined || value === 0
    ? ""
    : String(value).replace(".", decimalSeparator(t))
