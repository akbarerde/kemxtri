/**
 * The Back/Forward trail of the header: the pages visited in this window,
 * each at most once, so Back and Forward never cycle between the same
 * pages. Visiting a page that is already in the trail moves it to the end.
 * The top-level pages (Dashboard, Projects, Inventory and Chat) are end points: the trail
 * starts over there, so Back never leads away from them.
 *
 * Pure module with no imports, so scratch checks can load it directly.
 */
export interface Trail {
  /** Page hrefs, oldest first, each at most once. */
  entries: Array<string>
  /** Index of the current page in `entries`. */
  cursor: number
}

/** The top-level pages (and the sidebar tab homes), where the trail starts over. */
const ROOT_PATHS = new Set(["/", "/projects", "/inventory", "/chat"])

/** Whether `href` is a top-level page (search and hash ignored). */
export function isRoot(href: string): boolean {
  const path = href.split(/[?#]/)[0].replace(/\/$/, "") || "/"
  return ROOT_PATHS.has(path)
}

export const startTrail = (href: string): Trail => ({
  entries: [href],
  cursor: 0,
})

/**
 * Opening `href` from a link: pages ahead of the current one are dropped,
 * and an earlier visit of `href` is removed before it is added at the end.
 * A top-level page starts a new trail.
 */
export function visit(trail: Trail, href: string): Trail {
  if (trail.entries[trail.cursor] === href) return trail
  if (isRoot(href)) return startTrail(href)
  const kept = trail.entries
    .slice(0, trail.cursor + 1)
    .filter((entry) => entry !== href)
  return { entries: [...kept, href], cursor: kept.length }
}

/**
 * The current page's URL changed in place (a redirect, for example). When
 * it becomes a top-level page, the pages before it are dropped.
 */
export function replaceCurrent(trail: Trail, href: string): Trail {
  const current = trail.entries[trail.cursor]
  if (current === href) return trail
  if (isRoot(href)) {
    const ahead = trail.entries
      .slice(trail.cursor + 1)
      .filter((entry) => entry !== href)
    return { entries: [href, ...ahead], cursor: 0 }
  }
  const entries = trail.entries.filter((entry) => entry !== href)
  const cursor = entries.indexOf(current)
  entries[cursor] = href
  return { entries, cursor }
}

/** Moves to a page that is already in the trail, or visits it. */
export function moveTo(trail: Trail, href: string): Trail {
  const index = trail.entries.indexOf(href)
  return index === -1 ? visit(trail, href) : { ...trail, cursor: index }
}

export const canGoBack = (trail: Trail) => trail.cursor > 0

export const canGoForward = (trail: Trail) =>
  trail.cursor < trail.entries.length - 1

/** A trail read back from storage, if it is well formed. */
export function parseTrail(value: unknown): Trail | undefined {
  if (typeof value !== "object" || value === null) return undefined
  const { entries, cursor } = value as Partial<Trail>
  if (
    !Array.isArray(entries) ||
    entries.length === 0 ||
    !entries.every((entry) => typeof entry === "string") ||
    new Set(entries).size !== entries.length ||
    typeof cursor !== "number" ||
    !Number.isInteger(cursor) ||
    cursor < 0 ||
    cursor >= entries.length
  ) {
    return undefined
  }
  return { entries, cursor }
}
