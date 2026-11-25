/**
 * Wristband quantity parsing. Operators type thousands separators the
 * Indonesian way ("10.000") as often as the English way ("10,000"), so a
 * dot, comma or space followed by exactly three digits is a thousands
 * separator, never a decimal point.
 *
 * Pure module with no imports, so scratch checks can load it directly.
 */

export const QUANTITY_MIN = 1
export const QUANTITY_MAX = 100_000

/** Why a typed quantity was refused: empty, not a number, out of range. */
export type QuantityError = "empty" | "format" | "range"

export type QuantityResult =
  { ok: true; value: number } | { ok: false; error: QuantityError }

const PLAIN = /^\d+$/
// One separator kind throughout: "10.000", "1,000,000", "10 000".
const GROUPED = /^\d{1,3}([.,\u0020\u00a0\u202f])\d{3}(?:\1\d{3})*$/

/** Reads a typed quantity; accepts `500`, `10.000`, `10,000` or `10 000`. */
export function parseQuantity(text: string): QuantityResult {
  const trimmed = text.trim()
  if (trimmed === "") return { ok: false, error: "empty" }
  if (!PLAIN.test(trimmed) && !GROUPED.test(trimmed)) {
    return { ok: false, error: "format" }
  }
  const value = Number(trimmed.replace(/\D/g, ""))
  if (value < QUANTITY_MIN || value > QUANTITY_MAX) {
    return { ok: false, error: "range" }
  }
  return { ok: true, value }
}
