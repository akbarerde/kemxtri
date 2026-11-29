import { decimalSeparator, parseNumber } from "@/features/inventory/format"
import type { T } from "@/lib/i18n"

/** Mirrors the Rust cents, rates, and total limits. */
const MAX_RUPIAH = 10_000_000_000_000
export const MAX_QUANTITY = 1_000_000
const BASIS_POINTS = 10_000n

function parseValue(
  text: string,
  t: T,
  decimals: number,
  max: number,
  emptyIsZero: boolean
) {
  const value = parseNumber(text, t, emptyIsZero)
  const fraction = text
    .trim()
    .replace(/[\u00a0\u202f ]/g, "")
    .split(decimalSeparator(t))
    .at(1)
  return value !== null && value <= max && (fraction?.length ?? 0) <= decimals
    ? value
    : null
}

export const parsePrice = (text: string, t: T) =>
  parseValue(text, t, 2, MAX_RUPIAH, true)

export function parseRate(text: string, t: T) {
  const percent = parseValue(text, t, 2, 100, true)
  return percent === null ? null : Math.round(percent * 100)
}

export const parseQuantity = (text: string, t: T, emptyIsZero: boolean) =>
  parseValue(text, t, 0, MAX_QUANTITY, emptyIsZero)

function roundBasisPoints(value: bigint, rate: bigint) {
  return (value * rate + BASIS_POINTS / 2n) / BASIS_POINTS
}

export function lineSen(
  quantity: number,
  price: number | null,
  discountBp: number
) {
  const priceSen = BigInt(Math.round((price ?? 0) * 100))
  return roundBasisPoints(
    BigInt(quantity) * priceSen,
    BASIS_POINTS - BigInt(discountBp)
  )
}

export function salesTotals(sen: ReadonlyArray<bigint>, rateBp: number | null) {
  const subtotal = sen.reduce((sum, line) => sum + line, 0n)
  const tax = roundBasisPoints(subtotal, BigInt(rateBp ?? 0))
  const total = subtotal + tax
  if (total > BigInt(MAX_RUPIAH) * 100n) return null
  return {
    subtotal: Number(subtotal) / 100,
    tax: Number(tax) / 100,
    total: Number(total) / 100,
  }
}
