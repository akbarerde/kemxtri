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
