/**
 * Shows a backend message in the UI language. Rust sends a key into
 * `en/errors.ts` and the values of its `{slots}` (a `MessageDto`): a value is
 * text shown as is, a number formatted for the language, or another message
 * (a label, an engine failure) translated in turn.
 */
import { en } from "./en"
import { getTranslator } from "./index"
import type { MessageKey, T } from "./index"
import type { MessageDto, ParamDto } from "@workspace/api-client"

/** Whether the UI has text for `key` (Rust and the catalog agree). */
export function isMessageKey(key: string): key is MessageKey {
  return key in en
}

function param(value: ParamDto, t: T): string | number {
  if (value.text !== undefined) return value.text
  if (value.message !== undefined) return describe(value.message, t)
  const n = value.number ?? 0
  return Number.isInteger(n) ? n : t.number(n, { maximumFractionDigits: 3 })
}

/**
 * `message` in the current language (`t` defaults to it). A key the
 * catalog lacks shows as is, and is reported while developing.
 */
export function describe(message: MessageDto, t: T = getTranslator()): string {
  if (!isMessageKey(message.key)) {
    if (import.meta.env.DEV) {
      console.error(`No UI text for the backend message ${message.key}`)
    }
    return message.key
  }
  const params: Record<string, string | number> = {}
  for (const [name, value] of Object.entries(message.params)) {
    params[name] = param(value, t)
  }
  return t(message.key, params)
}
