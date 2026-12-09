/**
 * Category suggestions for the wristband form.
 *
 * Pure module with no imports, so scratch checks can load it directly.
 */

/**
 * Known categories that start with what was typed (case-insensitive, after
 * trimming), in the order of `all`. An exact match of the input is left
 * out: it is already chosen. Empty input suggests the first `limit`.
 */
export function suggestCategories(
  all: ReadonlyArray<string>,
  typed: string,
  limit = 8
): Array<string> {
  const query = typed.trim().toLowerCase()
  if (query === "") return all.slice(0, limit)
  return all
    .filter((category) => {
      const lower = category.toLowerCase()
      return lower.startsWith(query) && lower !== query
    })
    .slice(0, limit)
}
