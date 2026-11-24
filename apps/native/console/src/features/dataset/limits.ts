/**
 * Live "fits / too long" feedback for the code formats. These mirror the
 * dataset module's rules and messages (crates/modules/dataset/src/domain),
 * which stay the authority: the backend checks again on save.
 */
import type {
  NumberFormatDto,
  QrCharsetDto,
  QrFormatDto,
} from "@/lib/ipc/bindings"

export const QR_TEXT_MAX = 15
export const NUMBER_TEXT_MAX = 11

const CODE_TEXT = /^[0-9A-Z $%*+\-./:]*$/

export const CHARSET_SYMBOLS: Record<QrCharsetDto, string> = {
  hex: "0123456789ABCDEF",
  digits: "0123456789",
  alphanumeric: "0123456789ABCDEFGHJKLMNPQRSTUVWXYZ",
}

/** A fixed random-looking part per charset, for the example code. */
const SAMPLE_RANDOM: Record<QrCharsetDto, string> = {
  hex: "1E7BD98D6C4A2F05",
  digits: "4815162342987650",
  alphanumeric: "K7M2X9QF4T8R3WZP",
}

export interface FormatCheck {
  /** What a code (or the first number) looks like. */
  example: string
  /** Characters in each code. */
  length: number
  /** Why the format can't be saved, or `null`. */
  error: string | null
}

export function checkQrFormat(
  format: QrFormatDto,
  quantity: number
): FormatCheck {
  const randomLength = Number.isInteger(format.length) ? format.length : 0
  const length = [...format.prefix].length + randomLength
  const example =
    format.prefix + SAMPLE_RANDOM[format.charset].slice(0, randomLength)
  let error: string | null = null
  if (!CODE_TEXT.test(format.prefix)) {
    error = "Use only A–Z, 0–9, space and $ % * + - . / : here."
  } else if (randomLength < 4 || randomLength > 14) {
    error = "The random part must be 4 to 14 characters."
  } else if (length > QR_TEXT_MAX) {
    error = `QR codes can be at most 15 characters. This format makes ${length}.`
  } else if (
    Math.pow(CHARSET_SYMBOLS[format.charset].length, randomLength) <
    10 * quantity
  ) {
    error = `This format can't make ${quantity} unique codes. Make the random part longer.`
  }
  return { example, length, error }
}

/** The number text of record `no` (1-based). */
export function numberText(format: NumberFormatDto, no: number): string {
  return (
    format.prefix + String(format.start + no - 1).padStart(format.digits, "0")
  )
}

export function checkNumberFormat(
  format: NumberFormatDto,
  quantity: number
): FormatCheck & { last: string } {
  const digits = Number.isInteger(format.digits) ? format.digits : 0
  const length = [...format.prefix].length + digits
  const last = format.start + Math.max(quantity, 1) - 1
  let error: string | null = null
  if (!CODE_TEXT.test(format.prefix)) {
    error = "Use only A–Z, 0–9, space and $ % * + - . / : here."
  } else if (digits < 1 || digits > 9) {
    error = "Numbers can have 1 to 9 digits."
  } else if (
    !Number.isInteger(format.start) ||
    format.start < 0 ||
    format.start > 999_999_999
  ) {
    error = "The first number must be 0 to 999,999,999."
  } else if (length > NUMBER_TEXT_MAX) {
    error = `Numbers can be at most 11 characters. This format makes ${length}.`
  } else if (String(last).length > digits) {
    error = `Numbers up to ${last} need ${String(last).length} digits.`
  }
  return {
    example: numberText(format, 1),
    last: numberText(format, Math.max(quantity, 1)),
    length,
    error,
  }
}

/** Keeps code characters typed in lowercase readable: upper-cases them. */
export function upperCode(text: string): string {
  return text.toUpperCase()
}
