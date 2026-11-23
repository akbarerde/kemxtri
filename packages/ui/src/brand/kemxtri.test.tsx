import { createHash } from "node:crypto"
import { renderToStaticMarkup } from "react-dom/server"
import { describe, expect, it } from "vitest"

import { KemxtriLogo, KemxtriMark } from "./kemxtri"

/** The viewBox and every shape's geometry, ignoring fill and wrappers. */
function geometry(svg: string) {
  const viewBox = /viewBox="([^"]+)"/.exec(svg)?.[1]
  const shapes = [...svg.matchAll(/<(path|polygon|rect)\b([^>]*?)\/?>/g)].map(
    ([, tag, attrs]) => {
      const pick = (name: string) =>
        new RegExp(`\\b${name}="([^"]*)"`).exec(attrs)?.[1]
      if (tag === "path") return `path ${pick("d")}`
      if (tag === "polygon") return `polygon ${pick("points")}`
      return `rect ${pick("x")} ${pick("y")} ${pick("width")} ${pick("height")}`
    }
  )
  return { viewBox, shapes }
}

/**
 * SHA-256 of the geometry. The pinned values were taken from the original
 * brand artwork (mark-*.svg and logo-*.svg, verified identical to these
 * components before those files were removed from the repo), so any change
 * to a path, point or viewBox fails the test.
 */
const fingerprint = (svg: string) =>
  createHash("sha256")
    .update(JSON.stringify(geometry(svg)))
    .digest("hex")

describe.each([
  {
    name: "KemxtriMark",
    Component: KemxtriMark,
    slot: "kemxtri-mark",
    viewBox: "0 0 317.285 512",
    shapes: 1,
    hash: "4ed526f1fc2097f4e41146afdbdcaf6dc156c4df044c5f26c9b2cb81fad5390d",
  },
  {
    name: "KemxtriLogo",
    Component: KemxtriLogo,
    slot: "kemxtri-logo",
    viewBox: "0 0 3027.006 512",
    shapes: 7,
    hash: "fa5cef46f4fadd7c0e648a37b1e1cd0a20ba15adfc49ec5d4d0aaa8649fed000",
  },
])("$name", ({ Component, slot, viewBox, shapes, hash }) => {
  it("keeps the original artwork geometry", () => {
    const markup = renderToStaticMarkup(<Component />)
    const actual = geometry(markup)
    expect(actual.viewBox).toBe(viewBox)
    expect(actual.shapes).toHaveLength(shapes)
    expect(fingerprint(markup)).toBe(hash)
  })

  it("takes its color from currentColor instead of fixed fills", () => {
    const markup = renderToStaticMarkup(<Component />)
    expect(markup).toContain('fill="currentColor"')
    expect(markup).not.toMatch(/#[0-9a-f]{3,8}\b/i)
  })

  it("is labelled Kemxtri by default and accepts a custom label", () => {
    expect(renderToStaticMarkup(<Component />)).toMatch(
      /role="img"[^>]*aria-label="Kemxtri"/
    )
    expect(
      renderToStaticMarkup(<Component label="Kemxtri Console" />)
    ).toContain('aria-label="Kemxtri Console"')
  })

  it("can be decorative", () => {
    const markup = renderToStaticMarkup(<Component aria-hidden />)
    expect(markup).toContain('aria-hidden="true"')
    expect(markup).not.toContain("role=")
    expect(markup).not.toContain("aria-label=")
  })

  it("merges className and exposes its data-slot", () => {
    const markup = renderToStaticMarkup(
      <Component className="h-5 text-primary" />
    )
    expect(markup).toContain(`data-slot="${slot}"`)
    expect(markup).toMatch(/class="[^"]*\bh-5\b[^"]*\btext-primary\b/)
    expect(markup).not.toMatch(/class="[^"]*\bh-6\b/)
  })
})
