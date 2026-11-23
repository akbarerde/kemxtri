/**
 * Breadcrumb convention: a route's loader returns `{ crumb: string }` to
 * appear in the site header.
 *
 * Pure module with no imports, so scratch checks can load it directly.
 */
export function getCrumb(loaderData: unknown): string | undefined {
  if (
    typeof loaderData === "object" &&
    loaderData !== null &&
    "crumb" in loaderData &&
    typeof loaderData.crumb === "string"
  ) {
    return loaderData.crumb
  }
  return undefined
}
