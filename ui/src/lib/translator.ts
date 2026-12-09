/**
 * Turns a language's messages into a translator: `{slot}` params, plurals,
 * and number, date and size formatting in that language.
 * Free of the language store and of React, so a scratch script can load it.
 */

export type Language = "en" | "id"

/** A message, or its singular and plural forms (chosen by `count`). */
export type Message = string | { readonly one: string; readonly other: string }

/** The same keys as `T`, each with a message of its own. */
export type Messages<T> = { readonly [K in keyof T]: Message }

/** Values for `{slot}`s; numbers get thousands separators. */
export type Params = Readonly<Record<string, string | number>>

export interface Translator<TKey extends string = string> {
  (key: TKey, params?: Params): string
  /** A count with thousands separators: `10,000` or `10.000`. */
  count: (n: number) => string
  /** A number with `options`, such as one decimal: `0.1` or `0,1`. */
  number: (n: number, options?: Intl.NumberFormatOptions) => string
  /** A number with exactly `digits` decimals: `4.5` or `4,5`. */
  fixed: (n: number, digits?: number) => string
  /** A day and short month for chart axes: `24 Nov`. */
  dayMonth: (date: Date) => string
  /** A date: `24/11/2026`. */
  date: (ms: number | null) => string
  /** A date and time: `24 Nov 2026, 09:05` or `24 Nov 2026, 09.05`. */
  dateTime: (ms: number | null) => string
  /** A file size: `840 KB`, `12.4 MB` or `12,4 MB`. */
  bytes: (bytes: number | null) => string
  readonly language: Language
}

const NUMBER_LOCALE: Record<Language, string> = { en: "en-US", id: "id-ID" }
const DATE_LOCALE: Record<Language, string> = { en: "en-GB", id: "id-ID" }

const SLOT = /\{(\w+)\}/g

export function makeTranslator<TKey extends string>(
  language: Language,
  messages: Readonly<Record<TKey, Message>>
): Translator<TKey> {
  const numberLocale = NUMBER_LOCALE[language]
  const dateLocale = DATE_LOCALE[language]
  const counter = new Intl.NumberFormat(numberLocale)
  const plurals = new Intl.PluralRules(numberLocale)
  const dateTimeFormat = new Intl.DateTimeFormat(dateLocale, {
    day: "numeric",
    month: "short",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  })
  const dateFormat = new Intl.DateTimeFormat(dateLocale)
  const dayMonthFormat = new Intl.DateTimeFormat(dateLocale, {
    day: "numeric",
    month: "short",
  })

  const count = (n: number) => counter.format(n)
  const number = (n: number, options?: Intl.NumberFormatOptions) =>
    new Intl.NumberFormat(numberLocale, options).format(n)
  const fixed = (n: number, digits = 1) =>
    number(n, { minimumFractionDigits: digits, maximumFractionDigits: digits })
  const show = (value: string | number) =>
    typeof value === "number" ? count(value) : value

  const text = (key: TKey, amount?: unknown): string => {
    if (!(key in messages)) return key
    const message = messages[key]
    if (typeof message === "string") return message
    return typeof amount === "number" && plurals.select(amount) === "one"
      ? message.one
      : message.other
  }

  const translate = (key: TKey, params?: Params) => {
    const raw = text(key, params?.count)
    return params
      ? raw.replace(SLOT, (match, name: string) =>
          name in params ? show(params[name]) : match
        )
      : raw
  }

  return Object.assign(translate, {
    count,
    number,
    fixed,
    dayMonth: (date: Date) => dayMonthFormat.format(date),
    // Out-of-range stored timestamps render as missing instead of throwing
    // RangeError during render (JS Date range is ±8.64e15 ms).
    date: (ms: number | null) =>
      ms === null ||
      !Number.isFinite(ms) ||
      Math.abs(ms) > 8_640_000_000_000_000
        ? "—"
        : dateFormat.format(ms),
    dateTime: (ms: number | null) =>
      ms === null ||
      !Number.isFinite(ms) ||
      Math.abs(ms) > 8_640_000_000_000_000
        ? "—"
        : dateTimeFormat.format(ms),
    bytes: (bytes: number | null) => {
      if (bytes === null) return "—"
      if (bytes < 1024) return `${bytes} B`
      const kb = bytes / 1024
      if (kb < 1024) return `${Math.round(kb)} KB`
      return `${fixed(kb / 1024)} MB`
    },
    language,
  })
}
