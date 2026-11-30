/**
 * Helpers for errors thrown by the generated IPC commands.
 *
 * Commands reject with a `CommandError` (`{ kind, message, text, field? }`):
 * `text` is what the UI shows, in its language; `message` is the backend's
 * English for logs. Tauri itself may reject with a plain string or an
 * `Error`.
 */
import { translate } from "@/lib/i18n"
import { describe, isMessageKey } from "@/lib/i18n/describe"

import type { CommandError } from "@workspace/api-client"

const KINDS: ReadonlySet<string> = new Set([
  "Database",
  "Validation",
  "NotFound",
  "Conflict",
  "Unauthorized",
  "Forbidden",
  "Render",
])

export function isCommandError(e: unknown): e is CommandError {
  return (
    typeof e === "object" &&
    e !== null &&
    "kind" in e &&
    "message" in e &&
    "text" in e &&
    typeof e.kind === "string" &&
    KINDS.has(e.kind) &&
    typeof e.message === "string"
  )
}

/** The error's text in the UI language (its English when the UI lacks it). */
function shown(e: CommandError): string {
  return isMessageKey(e.text.key) ? describe(e.text) : e.message
}

/** A message that can be shown to the operator, in the UI language. */
export function commandErrorMessage(e: unknown): string {
  if (isCommandError(e)) return shown(e)
  if (e instanceof Error && e.message) return e.message
  if (typeof e === "string" && e) return e
  return translate("common.somethingWrong")
}

/** The message of a `Validation` or `Conflict` error on `field`. */
export function fieldError(e: unknown, field: string): string | undefined {
  if (
    isCommandError(e) &&
    (e.kind === "Validation" || e.kind === "Conflict") &&
    e.field === field
  ) {
    return shown(e)
  }
  return undefined
}

export function isNotFound(e: unknown): boolean {
  return isCommandError(e) && e.kind === "NotFound"
}

/** The server couldn't be reached (the outcome of the call is unknown). */
export function isOfflineError(e: unknown): boolean {
  return isCommandError(e) && e.text.key === "error.offline"
}

/** Another user saved the record first (its version moved on). */
export function isConflict(e: unknown): boolean {
  return (
    isCommandError(e) &&
    e.kind === "Conflict" &&
    e.text.key === "error.conflict"
  )
}
