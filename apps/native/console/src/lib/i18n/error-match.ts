/**
 * Shows a backend message in the UI language. Rust writes its messages in
 * English; each one has a template in `en/errors.ts`. A message is matched
 * against the templates, and its slots fill the same template in the
 * current language. A message without a template is shown as Rust wrote it.
 */
import { en } from "./en"
import { getTranslator } from "./index"
import type { MessageKey, T } from "./index"

/** Slots that hold another message or a label, translated in turn. */
const MESSAGE_SLOTS: ReadonlySet<string> = new Set([
  "problem",
  "reason",
  "field",
  "entity",
  "what",
])

/** A number as Rust writes it: `7`, `100,000` or `0.5`. */
const NUMBER = /^\d{1,3}(?:,\d{3})*(?:\.\d+)?$|^\d+(?:\.\d+)?$/

interface Template {
  key: MessageKey
  pattern: RegExp
  slots: ReadonlyArray<string>
  /** Characters outside slots: the more, the more specific. */
  literal: number
}

const escape = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")

function compile(key: MessageKey, text: string): Template {
  const slots: string[] = []
  let literal = 0
  const source = text
    .split(/(\{\w+\})/)
    .map((part) => {
      const slot = /^\{(\w+)\}$/.exec(part)
      if (slot) {
        slots.push(slot[1])
        return "(.+?)"
      }
      literal += part.length
      return escape(part)
    })
    .join("")
  return { key, pattern: new RegExp(`^${source}$`, "s"), slots, literal }
}

// Most specific first, so "Element {n}: text size must be 3 to 72 pt." wins
// over "Element {n}: {problem}".
const TEMPLATES: ReadonlyArray<Template> = Object.entries(en)
  .filter(([key]) => key.startsWith("error."))
  .map(([key, text]) => compile(key as MessageKey, text as string))
  .sort((a, b) => b.literal - a.literal)

function slotValue(slot: string, value: string, t: T): string | number {
  if (MESSAGE_SLOTS.has(slot)) return match(value, t) ?? value
  if (NUMBER.test(value)) {
    const number = Number(value.replaceAll(",", ""))
    return Number.isInteger(number)
      ? number
      : t.number(number, { maximumFractionDigits: 3 })
  }
  return value
}

function match(message: string, t: T): string | undefined {
  for (const template of TEMPLATES) {
    const found = template.pattern.exec(message)
    if (!found) continue
    const params: Record<string, string | number> = {}
    template.slots.forEach((slot, index) => {
      params[slot] = slotValue(slot, found[index + 1], t)
    })
    return t(template.key, params)
  }
  // Rust adds a full stop to some messages it embeds ("Element 2: the
  // text is empty."): match without it.
  if (message.endsWith(".")) {
    const inner = match(message.slice(0, -1), t)
    if (inner !== undefined) return `${inner}.`
  }
  return undefined
}

/** `message` in the current language (`t` defaults to it). */
export function translateMessage(message: string, t: T = getTranslator()) {
  if (t.language === "en") return message
  return match(message, t) ?? message
}
