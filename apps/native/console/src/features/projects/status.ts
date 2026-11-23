/**
 * Wristband status tabs, labels and counts.
 *
 * Pure module with relative imports only, so scratch checks can load it.
 */
import type { WristbandStatusDto } from "../../lib/ipc/bindings"

export type StatusTab = "all" | "in_progress" | "ready_to_export" | "exported"

export const STATUS_TABS: ReadonlyArray<StatusTab> = [
  "all",
  "in_progress",
  "ready_to_export",
  "exported",
]

export const STATUS_LABELS: Record<WristbandStatusDto, string> = {
  in_progress: "In progress",
  ready_to_export: "Ready to export",
  exported: "Exported",
}

export const TAB_LABELS: Record<StatusTab, string> = {
  all: "All",
  ...STATUS_LABELS,
}

interface HasStatus {
  status: WristbandStatusDto
}

export function filterByStatus<T extends HasStatus>(
  rows: ReadonlyArray<T>,
  tab: StatusTab,
): Array<T> {
  return tab === "all" ? [...rows] : rows.filter((row) => row.status === tab)
}

export function countByStatus(
  rows: ReadonlyArray<HasStatus>,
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
