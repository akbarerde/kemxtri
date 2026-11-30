import { decimalSeparator, parseNumber } from "@/features/inventory/format"
import type { T } from "@/lib/i18n"
import type { AccountDto, DateRange } from "@workspace/api-client"

export const MAX_SEN = 9_223_372_036_854_775_807n
const groupFormat = {
  en: new Intl.NumberFormat("en-US"),
  id: new Intl.NumberFormat("id-ID"),
}

export function rupiah(value: string | bigint, t: T) {
  const sen = BigInt(value)
  const magnitude = sen < 0n ? -sen : sen
  const whole = groupFormat[t.language].format(magnitude / 100n)
  const fraction = magnitude % 100n
  const decimal = fraction
    ? decimalSeparator(t) + String(fraction).padStart(2, "0")
    : ""
  return `${sen < 0n ? "−" : ""}Rp ${whole}${decimal}`
}

export function scaledInput(value: string, t: T) {
  const sen = BigInt(value)
  const magnitude = sen < 0n ? -sen : sen
  const fraction = (magnitude % 100n)
    .toString()
    .padStart(2, "0")
    .replace(/0$/, "")
  const suffix = magnitude % 100n ? decimalSeparator(t) + fraction : ""
  return `${sen < 0n ? "-" : ""}${magnitude / 100n}${suffix}`
}

/** Reuse inventory's localized number syntax and convert digits to sen exactly. */
export function readScaled(text: string, t: T, signed = false): string | null {
  const trimmed = text.trim()
  if (!trimmed) return "0"
  const negative = trimmed.startsWith("-") || trimmed.startsWith("−")
  if (negative && !signed) return null
  const magnitude = negative ? trimmed.slice(1) : trimmed
  if (parseNumber(magnitude, t) === null) return null

  const decimal = decimalSeparator(t)
  const group = decimal === "," ? "." : ","
  const [whole, fraction = ""] = magnitude
    .trim()
    .replace(/[\u00a0\u202f ]/g, "")
    .split(decimal)
  if (fraction.length > 2) return null
  const scaled =
    BigInt(whole.replaceAll(group, "")) * 100n + BigInt(fraction.padEnd(2, "0"))
  return scaled <= MAX_SEN ? (negative ? -scaled : scaled).toString() : null
}

export function today() {
  const date = new Date()
  const month = String(date.getMonth() + 1).padStart(2, "0")
  const day = String(date.getDate()).padStart(2, "0")
  return `${date.getFullYear()}-${month}-${day}`
}

export const localOffset = () => -new Date().getTimezoneOffset()
export const displayDate = (date: string, t: T) =>
  t.date(new Date(`${date}T00:00:00`).getTime())

/**
 * Reversals store the language-neutral marker "Reversal of <number>" as
 * their memo; show it in the UI language.
 */
export function memoText(memo: string, t: T) {
  const reversal = /^Reversal of (\S+)$/.exec(memo)
  return reversal ? t("finance.reversalOf", { number: reversal[1] }) : memo
}

export function accountName(account: AccountDto) {
  return `${account.code} ${account.name}`
}

export function accountOptions(
  accounts: Array<AccountDto>,
  eligible: (account: AccountDto) => boolean,
  current: string | null = null
) {
  return accounts
    .filter((account) => eligible(account) || account.id === current)
    .map((account) => ({
      value: account.id,
      label: accountName(account),
      disabled: !eligible(account),
    }))
}

export function invalidRange(dates: DateRange) {
  return !!dates.from && !!dates.to && dates.from > dates.to
}
