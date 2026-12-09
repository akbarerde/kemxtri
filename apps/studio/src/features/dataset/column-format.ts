/**
 * Create Data columns: drafts as the dialog edits them, the rules and
 * messages of the dataset module (mirrored so mistakes show while typing;
 * the backend stays the authority), and live examples.
 *
 * Pure module with relative imports only, so scratch checks can load it.
 */
import type { ColumnDto, ColumnInput } from "../../lib/ipc/bindings"
import type { MessageKey, Params } from "../../lib/i18n"

export type ColumnFormat = "uid" | "sequential" | "static"

/** Format names used to recognize a column's name. */
export const FORMAT_NAMES: Record<ColumnFormat, string> = {
  uid: "UID",
  sequential: "Sequential Number",
  static: "Static",
}

/** The format as the UI names it. */
export const FORMAT_LABEL_KEYS: Record<ColumnFormat, MessageKey> = {
  uid: "data.format.uid",
  sequential: "data.format.sequential",
  static: "data.format.static",
}

/** One column as typed: numbers stay text until checked. */
export interface ColumnDraft {
  key: number
  name: string
  format: ColumnFormat
  prefix: string
  /** UID: hexadecimal characters. */
  length: string
  /** Sequential: digits. */
  digits: string
  /** Sequential: first number. */
  start: string
  /** Static: the text. */
  value: string
}

export const MAX_COLUMNS = 20
const NAME_MAX = 40
const PREFIX_MAX = 4
const STATIC_MAX = 40

/** A broken rule: the backend's message for it (`error.data.*`). */
export interface ColumnProblem {
  key: MessageKey
  params?: Params
}

const MESSAGES = {
  noColumns: { key: "error.data.noColumns" },
  emptyName: { key: "error.data.columnName" },
  longName: { key: "error.data.columnNameLong" },
  duplicateName: { key: "error.data.columnNamesUnique" },
  tooMany: { key: "error.data.tooManyColumns" },
  prefix: { key: "error.data.prefix" },
  hexLength: { key: "error.data.hexLength" },
  digits: { key: "error.data.digits" },
  start: { key: "error.data.firstNumber" },
  staticText: { key: "error.data.staticText" },
} as const satisfies Record<string, ColumnProblem>

/** Upper case, letters and digits only, at most 4: what a prefix may be. */
export function cleanPrefix(text: string): string {
  return text
    .toUpperCase()
    .replace(/[^A-Z0-9]/g, "")
    .slice(0, PREFIX_MAX)
}

/** Digits only. */
export function digitsOnly(text: string): string {
  return text.replace(/\D/g, "")
}

const lead = (prefix: string) => (prefix === "" ? "" : `${prefix}-`)

const isPrefix = (prefix: string) =>
  Array.from(prefix).length <= PREFIX_MAX && /^[A-Z0-9]*$/.test(prefix)

/** A new column with the chosen format and empty inputs. */
export function newColumn(format: ColumnFormat, key: number): ColumnDraft {
  return {
    key,
    name: "",
    format,
    prefix: "",
    length: "",
    digits: "",
    start: "",
    value: "",
  }
}

/** An editable draft of a saved created column. */
export function fromColumn(column: ColumnDto, key: number): ColumnDraft | null {
  if (column.kind.kind === "imported") return null
  const base = { ...newColumn(column.kind.kind, key), name: column.name }
  switch (column.kind.kind) {
    case "uid":
      return {
        ...base,
        format: "uid",
        prefix: column.kind.prefix,
        length: String(column.kind.length),
      }
    case "sequential":
      return {
        ...base,
        format: "sequential",
        prefix: column.kind.prefix,
        digits: String(column.kind.digits),
        start: String(column.kind.start),
      }
    case "static":
      return { ...base, format: "static", value: column.kind.value }
  }
}

export interface ColumnCheck {
  /** The rule this column breaks, if any (names are checked as a set). */
  error: ColumnProblem | null
  /** Row 1 (and the last row for numbers), for example `VVIP-000001`. */
  example: string
}

/** Checks one column's format for `rows` rows and gives an example. */
export function checkColumn(draft: ColumnDraft, rows: number): ColumnCheck {
  switch (draft.format) {
    case "uid": {
      const length = Number(draft.length || "0")
      const example =
        draft.length === ""
          ? ""
          : `${lead(draft.prefix)}${"1E7BD98D6C3A".slice(0, Math.max(0, Math.min(length, 10)))}`
      if (!isPrefix(draft.prefix)) return { error: MESSAGES.prefix, example }
      if (length < 4 || length > 10) {
        return { error: MESSAGES.hexLength, example }
      }
      if (16 ** length < 10 * rows) {
        return {
          error: { key: "error.data.uniqueCodes", params: { rows } },
          example,
        }
      }
      return { error: null, example }
    }
    case "sequential": {
      const digits = Number(draft.digits || "0")
      // Validate before building any padStart example: a landed digits value
      // far outside 1..=6 must not size an allocation on every render.
      if (digits < 1 || digits > 6)
        return { error: MESSAGES.digits, example: "" }
      const start = draft.start === "" ? -1 : Number(draft.start)
      const pad = (n: number) =>
        `${lead(draft.prefix)}${String(n).padStart(Math.min(Math.max(digits, 1), 6), "0")}`
      const last = Math.max(start, 0) + Math.max(rows, 1) - 1
      const example =
        draft.digits === "" || draft.start === ""
          ? ""
          : `${pad(Math.max(start, 0))} … ${pad(last)}`
      if (!isPrefix(draft.prefix)) return { error: MESSAGES.prefix, example }
      if (start < 0 || start > 999_999) {
        return { error: MESSAGES.start, example }
      }
      const needed = String(last).length
      if (needed > digits) {
        return {
          error: { key: "error.data.needDigits", params: { last, needed } },
          example,
        }
      }
      return { error: null, example }
    }
    case "static": {
      const value = draft.value
      const ok =
        Array.from(value).length >= 1 &&
        Array.from(value).length <= STATIC_MAX &&
        value.trim() !== "" &&
        /^[\p{L}\p{N} ]+$/u.test(value)
      return { error: ok ? null : MESSAGES.staticText, example: value }
    }
  }
}

/** Name rules over the whole set: `error` per column key, plus a set-wide one. */
export function checkNames(drafts: ReadonlyArray<ColumnDraft>): {
  byKey: Map<number, ColumnProblem>
  error: ColumnProblem | null
} {
  const byKey = new Map<number, ColumnProblem>()
  if (drafts.length === 0) return { byKey, error: MESSAGES.noColumns }
  if (drafts.length > MAX_COLUMNS) return { byKey, error: MESSAGES.tooMany }
  const seen = new Map<string, number>()
  for (const draft of drafts) {
    const name = draft.name.trim()
    if (name === "") {
      byKey.set(draft.key, MESSAGES.emptyName)
      continue
    }
    if (Array.from(name).length > NAME_MAX) {
      byKey.set(draft.key, MESSAGES.longName)
      continue
    }
    const lower = name.toLowerCase()
    const first = seen.get(lower)
    if (first !== undefined) {
      byKey.set(draft.key, MESSAGES.duplicateName)
      byKey.set(first, MESSAGES.duplicateName)
    } else {
      seen.set(lower, draft.key)
    }
  }
  return { byKey, error: null }
}

/** Whether the drafts would create exactly `columns` again. */
export function sameColumns(
  drafts: ReadonlyArray<ColumnDraft>,
  columns: ReadonlyArray<ColumnDto>
): boolean {
  const canon = (c: ColumnInput | ColumnDto) =>
    JSON.stringify([
      c.name,
      Object.entries(c.kind).sort(([a], [b]) => a.localeCompare(b)),
    ])
  return (
    drafts.length === columns.length &&
    drafts.every(
      (draft, i) => canon(toColumnInput(draft)) === canon(columns[i])
    )
  )
}

/** The IPC input for a valid draft. */
export function toColumnInput(draft: ColumnDraft): ColumnInput {
  const name = draft.name.trim()
  switch (draft.format) {
    case "uid":
      return {
        name,
        kind: {
          kind: "uid",
          prefix: draft.prefix,
          length: Number(draft.length),
        },
      }
    case "sequential":
      return {
        name,
        kind: {
          kind: "sequential",
          prefix: draft.prefix,
          digits: Number(draft.digits),
          start: Number(draft.start),
        },
      }
    case "static":
      return { name, kind: { kind: "static", value: draft.value } }
  }
}
