/**
 * Helpers for errors thrown by the generated IPC commands.
 *
 * Commands reject with a `CommandError` (`{ kind, message, field? }`);
 * Tauri itself may reject with a plain string or an `Error`.
 */
import { translate } from "@/lib/i18n"
import { translateMessage } from "@/lib/i18n/error-match"

import type { CommandError } from "./bindings"

const KINDS: ReadonlySet<string> = new Set([
  "Database",
  "Validation",
  "NotFound",
  "Conflict",
  "Render",
])

export function isCommandError(e: unknown): e is CommandError {
  return (
    typeof e === "object" &&
    e !== null &&
    "kind" in e &&
    "message" in e &&
    typeof e.kind === "string" &&
    KINDS.has(e.kind) &&
    typeof e.message === "string"
  )
}

/** A message that can be shown to the operator, in the UI language. */
export function commandErrorMessage(e: unknown): string {
  if (isCommandError(e)) return translateMessage(e.message)
  if (e instanceof Error && e.message) return translateMessage(e.message)
  if (typeof e === "string" && e) return translateMessage(e)
  return translate("common.somethingWrong")
}

/** The message of a `Validation` or `Conflict` error on `field`. */
export function fieldError(e: unknown, field: string): string | undefined {
  if (
    isCommandError(e) &&
    (e.kind === "Validation" || e.kind === "Conflict") &&
    e.field === field
  ) {
    return translateMessage(e.message)
  }
  return undefined
}

export function isNotFound(e: unknown): boolean {
  return isCommandError(e) && e.kind === "NotFound"
}
