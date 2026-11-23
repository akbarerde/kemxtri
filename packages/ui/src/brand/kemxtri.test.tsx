import { readFileSync } from "node:fs"
import { renderToStaticMarkup } from "react-dom/server"
import { describe, expect, it } from "vitest"

import { KemxtriLogo, KemxtriMark } from "./kemxtri"

const asset = (name: string) =>
  readFileSync(new URL(`./assets/${name}`, import.meta.url), "utf8")

/** The viewBox and every shape's geometry, ignoring fill, title and wrappers. */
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

describe.each([
  {
    name: "KemxtriMark",
    Component: KemxtriMark,
    file: "mark",
    slot: "kemxtri-mark",
  },
  {
    name: "KemxtriLogo",
    Component: KemxtriLogo,
    file: "logo",
    slot: "kemxtri-logo",
  },
])("$name", ({ Component, file, slot }) => {
  it("matches the source artwork exactly", () => {
    const light = geometry(asset(`${file}-light.svg`))
    expect(geometry(asset(`${file}-dark.svg`))).toEqual(light)
    expect(light.shapes.length).toBeGreaterThan(0)
    expect(geometry(renderToStaticMarkup(<Component />))).toEqual(light)
  })

  it("takes its color from currentColor instead of fixed fills", () => {
    const markup = renderToStaticMarkup(<Component />)
    expect(markup).toContain('fill="currentColor"')
    expect(markup).not.toMatch(/#e5e5e5|#262626/i)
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
