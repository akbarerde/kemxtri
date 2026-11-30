/**
 * Human-readable file sizes (binary units, one decimal).
 *
 * Pure module with type imports only, so scratch checks can load it.
 */
import type { Translator } from "../../lib/i18n/translator"

export function formatFileSize(
  bytes: number,
  t: Pick<Translator, "fixed">
): string {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${t.fixed(bytes / 1024)} KB`
  return `${t.fixed(bytes / (1024 * 1024))} MB`
}
