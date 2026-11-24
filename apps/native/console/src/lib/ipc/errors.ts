/**
 * Helpers for errors thrown by the generated IPC commands.
 *
 * Commands reject with a `CommandError` (`{ kind, message, field? }`);
 * Tauri itself may reject with a plain string or an `Error`.
 */
import type { CodeCheckDto, CommandError } from "./bindings"

const KINDS: ReadonlySet<string> = new Set([
  "Database",
  "Validation",
  "NotFound",
  "Conflict",
  "Render",
  "RowProblems",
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

/** A message that can be shown to the operator as-is. */
export function commandErrorMessage(e: unknown): string {
  if (isCommandError(e)) return e.message
  if (e instanceof Error && e.message) return e.message
  if (typeof e === "string" && e) return e
  return "Something went wrong"
}

/** The message of a `Validation` or `Conflict` error on `field`. */
export function fieldError(e: unknown, field: string): string | undefined {
  if (
    isCommandError(e) &&
    (e.kind === "Validation" || e.kind === "Conflict") &&
    e.field === field
  ) {
    return e.message
  }
  return undefined
}

/** The rows behind a `RowProblems` error (imported or typed codes). */
export function rowProblems(e: unknown): CodeCheckDto | undefined {
  return isCommandError(e) && e.kind === "RowProblems" ? e.check : undefined
}

export function isNotFound(e: unknown): boolean {
  return isCommandError(e) && e.kind === "NotFound"
}
