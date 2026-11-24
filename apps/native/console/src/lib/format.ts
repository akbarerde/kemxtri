/**
 * Display formatting shared by pages.
 *
 * IPC timestamps are `number | null`: specta types Rust `f64` as nullable
 * because serde writes NaN as `null`. The backend never sends NaN, but the
 * type is honest about it.
 */
export function formatDate(ms: number | null): string {
  return ms === null ? "—" : new Date(ms).toLocaleDateString("en-GB")
}

/** A date with its time, for example `24 Nov 2026, 09:05`. */
export function formatDateTime(ms: number | null): string {
  return ms === null
    ? "—"
    : new Date(ms).toLocaleString("en-GB", {
        day: "numeric",
        month: "short",
        year: "numeric",
        hour: "2-digit",
        minute: "2-digit",
      })
}

/** A file size, for example `840 KB` or `12.4 MB`. */
export function formatBytes(bytes: number | null): string {
  if (bytes === null) return "—"
  if (bytes < 1024) return `${bytes} B`
  const kb = bytes / 1024
  if (kb < 1024) return `${Math.round(kb)} KB`
  return `${(kb / 1024).toFixed(1)} MB`
}

const counter = new Intl.NumberFormat("en-US")

/** A count with thousands separators, for example `10,000`. */
export function formatCount(n: number): string {
  return counter.format(n)
}
