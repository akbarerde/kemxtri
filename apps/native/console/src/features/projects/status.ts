/**
 * Wristband status tabs, labels and counts.
 *
 * Pure module with relative imports only, so scratch checks can load it.
 */
import type { WristbandStatusDto } from "../../lib/ipc/bindings"
import type { MessageKey } from "../../lib/i18n"

export type StatusTab = "all" | "in_progress" | "ready_to_export" | "exported"

export const STATUS_TABS: ReadonlyArray<StatusTab> = [
  "all",
  "in_progress",
  "ready_to_export",
  "exported",
]

export const STATUS_LABEL_KEYS: Record<WristbandStatusDto, MessageKey> = {
  in_progress: "wristband.status.in_progress",
  ready_to_export: "wristband.status.ready_to_export",
  exported: "wristband.status.exported",
}

export const TAB_LABEL_KEYS: Record<StatusTab, MessageKey> = {
  all: "common.all",
  ...STATUS_LABEL_KEYS,
}

interface HasStatus {
  status: WristbandStatusDto
}

export function filterByStatus<T extends HasStatus>(
  rows: ReadonlyArray<T>,
  tab: StatusTab
): Array<T> {
  return tab === "all" ? [...rows] : rows.filter((row) => row.status === tab)
}

export function countByStatus(
  rows: ReadonlyArray<HasStatus>
): Record<StatusTab, number> {
  const counts: Record<StatusTab, number> = {
    all: rows.length,
    in_progress: 0,
    ready_to_export: 0,
    exported: 0,
  }
  for (const row of rows) counts[row.status] += 1
  return counts
}
