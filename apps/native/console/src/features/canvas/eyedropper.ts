import { rgbToCmyk } from "./element"
import type { Color } from "./element"

/** Sample the printable layers at the clicked point, without editor guides. */
export async function sampleCanvasColor(
  trigger: HTMLElement,
  signal: AbortSignal
): Promise<Color | null> {
  const area = trigger
    .closest("[data-canvas-editor]")
    ?.querySelector<HTMLElement>("[data-area]")
  if (!area) throw new Error("Canvas is unavailable")
  const sample = await new Promise<{
    x: number
    y: number
    scale: number
  } | null>((resolve) => {
    const listeners = new AbortController()
    const options = { capture: true, signal: listeners.signal }
    const finish = (point: { x: number; y: number; scale: number } | null) => {
      listeners.abort()
      signal.removeEventListener("abort", cancel)
      delete area.dataset.samplingColor
      resolve(point)
    }
    const cancel = () => finish(null)
    signal.addEventListener("abort", cancel, { once: true })
    area.dataset.samplingColor = ""
    window.addEventListener(
      "keydown",
      (event) => {
        if (event.key !== "Escape") return
        event.preventDefault()
        event.stopPropagation()
        cancel()
        trigger.focus()
      },
      options
    )
    window.addEventListener(
      "pointerdown",
      (event) => {
        if (event.target instanceof Node && area.contains(event.target)) {
          event.preventDefault()
          event.stopPropagation()
        }
      },
      options
    )
    window.addEventListener(
      "click",
      (event) => {
        if (!(event.target instanceof Node) || !area.contains(event.target)) {
          cancel()
          return
        }
        event.preventDefault()
        event.stopPropagation()
        const band = area.querySelector<SVGRectElement>("[data-color-band]")
        const matrix = band?.getScreenCTM()
        if (!band || !matrix) return
        const { x, y } = new DOMPoint(
          event.clientX,
          event.clientY
        ).matrixTransform(matrix.inverse())
        if (
          x < 0 ||
          y < 0 ||
          x >= band.width.baseVal.value ||
          y >= band.height.baseVal.value
        )
          return
        finish({ x, y, scale: matrix.a * window.devicePixelRatio })
        trigger.focus()
      },
      options
    )
  })
  if (!sample || signal.aborted) return null

  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg")
  const pixel = 1 / sample.scale
  svg.setAttribute("width", "1")
  svg.setAttribute("height", "1")
  svg.setAttribute(
    "viewBox",
    `${sample.x - pixel / 2} ${sample.y - pixel / 2} ${pixel} ${pixel}`
  )
  for (const layer of area.querySelectorAll("[data-color-source]")) {
    const copy = layer.cloneNode(true) as SVGElement
    copy.removeAttribute("clip-path")
    for (const warning of copy.querySelectorAll("[data-color-warning]")) {
      warning.remove()
    }
    svg.append(copy)
  }
  const blob = new Blob([new XMLSerializer().serializeToString(svg)], {
    type: "image/svg+xml;charset=utf-8",
  })
  const url = URL.createObjectURL(blob)
  try {
    const image = new Image()
    image.src = url
    await image.decode()
    const canvas = document.createElement("canvas")
    canvas.width = canvas.height = 1
    const context = canvas.getContext("2d")
    if (!context) throw new Error("Color sampling is unavailable")
    context.drawImage(image, 0, 0)
    const [r, g, b] = context.getImageData(0, 0, 1, 1).data
    return rgbToCmyk(r, g, b)
  } finally {
    URL.revokeObjectURL(url)
  }
}
