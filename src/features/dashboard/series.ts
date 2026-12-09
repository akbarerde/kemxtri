/**
 * Daily export series for the dashboard chart.
 *
 * Pure module with relative imports only, so scratch checks can load it.
 */
import type { DailyExports } from "../../lib/ipc/bindings"

export type RangeDays = 7 | 30 | 90

const DAY_MS = 24 * 60 * 60 * 1000

/** `YYYY-MM-DD` of `date` in local time. */
export function localIsoDate(date: Date): string {
  const y = date.getFullYear()
  const m = String(date.getMonth() + 1).padStart(2, "0")
  const d = String(date.getDate()).padStart(2, "0")
  return `${y}-${m}-${d}`
}

/** A local `Date` at midnight for a `YYYY-MM-DD` string. */
export function parseIsoDate(iso: string): Date {
  const [y, m, d] = iso.split("-").map(Number)
  return new Date(y, m - 1, d)
}

/**
 * Exactly `days` entries, oldest first, ending at `today` (`YYYY-MM-DD`).
 * Days without exports are filled with zeros.
 */
export function fillDays(
  data: ReadonlyArray<DailyExports>,
  days: RangeDays,
  today: string
): Array<DailyExports> {
  const byDate = new Map(data.map((entry) => [entry.date, entry]))
  // Step in UTC so daylight-saving changes never skip or repeat a day.
  const end = Date.parse(`${today}T00:00:00Z`)
  return Array.from({ length: days }, (_, i) => {
    const date = new Date(end - (days - 1 - i) * DAY_MS)
      .toISOString()
      .slice(0, 10)
    return byDate.get(date) ?? { date, sheets: 0, wristbands: 0 }
  })
}
