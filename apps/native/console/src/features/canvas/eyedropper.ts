import { cmykToCss, rgbToCmyk } from "./element"
import type { Color } from "./element"

const EYEDROPPER_CURSOR = `url("data:image/svg+xml,${encodeURIComponent(
  '<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none">' +
    '<g stroke="#ffffff" stroke-width="3.5" stroke-linecap="round" stroke-linejoin="round">' +
    '<path d="M11 7l6 6"/>' +
    '<path d="M4 16l11.7 -11.7a1 1 0 0 1 1.4 0l2.6 2.6a1 1 0 0 1 0 1.4l-11.7 11.7h-4v-4z"/>' +
    "</g>" +
    '<g stroke="#09090b" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">' +
    '<path d="M11 7l6 6"/>' +
    '<path d="M4 16l11.7 -11.7a1 1 0 0 1 1.4 0l2.6 2.6a1 1 0 0 1 0 1.4l-11.7 11.7h-4v-4z"/>' +
    "</g>" +
    "</svg>"
)}") 4 20, crosshair`

interface BandPoint {
  x: number
  y: number
  scale: number
}

interface BandRaster {
  widthMm: number
  heightMm: number
  canvasWidth: number
  canvasHeight: number
  context: CanvasRenderingContext2D
}

function bandPoint(
  area: HTMLElement,
  clientX: number,
  clientY: number
): BandPoint | null {
  const band = area.querySelector<SVGRectElement>("[data-color-band]")
  const matrix = band?.getScreenCTM()
  if (!band || !matrix) return null
  const { x, y } = new DOMPoint(clientX, clientY).matrixTransform(
    matrix.inverse()
  )
  if (
    x < 0 ||
    y < 0 ||
    x >= band.width.baseVal.value ||
    y >= band.height.baseVal.value
  ) {
    return null
  }
  return { x, y, scale: matrix.a * window.devicePixelRatio }
}

async function rasterizeBand(area: HTMLElement): Promise<BandRaster | null> {
  const band = area.querySelector<SVGRectElement>("[data-color-band]")
  const matrix = band?.getScreenCTM()
  if (!band) return null
  const widthMm = band.width.baseVal.value
  const heightMm = band.height.baseVal.value
  if (widthMm <= 0 || heightMm <= 0) return null
  const scale = Math.max(
    4,
    Math.min(16, Math.ceil((matrix?.a ?? 4) * window.devicePixelRatio))
  )
  const canvasWidth = Math.max(1, Math.round(widthMm * scale))
  const canvasHeight = Math.max(1, Math.round(heightMm * scale))
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg")
  svg.setAttribute("width", String(canvasWidth))
  svg.setAttribute("height", String(canvasHeight))
  svg.setAttribute("viewBox", `0 0 ${widthMm} ${heightMm}`)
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
    canvas.width = canvasWidth
    canvas.height = canvasHeight
    const context = canvas.getContext("2d", { willReadFrequently: true })
    if (!context) return null
    context.drawImage(image, 0, 0, canvasWidth, canvasHeight)
    return { widthMm, heightMm, canvasWidth, canvasHeight, context }
  } catch {
    return null
  } finally {
    URL.revokeObjectURL(url)
  }
}

function sampleFromRaster(
  raster: BandRaster,
  x: number,
  y: number
): { hex: string; color: Color } {
  const px = Math.min(
    raster.canvasWidth - 1,
    Math.max(0, Math.floor((x / raster.widthMm) * raster.canvasWidth))
  )
  const py = Math.min(
    raster.canvasHeight - 1,
    Math.max(0, Math.floor((y / raster.heightMm) * raster.canvasHeight))
  )
  const [r, g, b] = raster.context.getImageData(px, py, 1, 1).data
  const toHex = (v: number) => v.toString(16).padStart(2, "0").toUpperCase()
  return {
    hex: `#${toHex(r)}${toHex(g)}${toHex(b)}`,
    color: rgbToCmyk(r, g, b),
  }
}

/** Sample the printable layers at the clicked point, without editor guides. */
export async function sampleCanvasColor(
  trigger: HTMLElement,
  signal: AbortSignal
): Promise<Color | null> {
  const area = trigger
    .closest("[data-canvas-editor]")
    ?.querySelector<HTMLElement>("[data-area]")
  if (!area) throw new Error("Canvas is unavailable")

  let raster: BandRaster | null = null
  let lastPointer: {
    clientX: number
    clientY: number
    target: EventTarget | null
  } | null = null

  const badge = document.createElement("div")
  badge.className =
    "pointer-events-none absolute top-0 left-0 z-30 hidden items-center gap-1.5 rounded-md border bg-popover/95 px-2 py-1 text-xs font-medium text-popover-foreground shadow-md backdrop-blur-xs"

  const swatch = document.createElement("span")
  swatch.className = "size-3.5 shrink-0 rounded-sm ring-1 ring-foreground/25"

  const label = document.createElement("span")
  label.className = "font-mono tabular-nums"

  badge.append(swatch, label)
  area.append(badge)

  const hidePreview = () => {
    badge.classList.add("hidden")
    badge.classList.remove("flex")
  }

  const updatePreview = (
    clientX: number,
    clientY: number,
    target: EventTarget | null
  ) => {
    if (!(target instanceof Node) || !area.contains(target) || !raster) {
      hidePreview()
      return
    }
    const point = bandPoint(area, clientX, clientY)
    if (!point) {
      hidePreview()
      return
    }
    const sampled = sampleFromRaster(raster, point.x, point.y)
    swatch.style.background = cmykToCss(sampled.color)
    label.textContent = sampled.hex
    badge.classList.remove("hidden")
    badge.classList.add("flex")

    const rect = area.getBoundingClientRect()
    const localX = clientX - rect.left
    const localY = clientY - rect.top
    const badgeW = badge.offsetWidth || 84
    const badgeH = badge.offsetHeight || 26
    const left =
      localX + 20 + badgeW <= rect.width - 8
        ? localX + 20
        : Math.max(8, localX - badgeW - 12)
    const top = Math.min(
      Math.max(8, localY - Math.round(badgeH / 2) - 4),
      Math.max(8, rect.height - badgeH - 8)
    )
    badge.style.transform = `translate3d(${Math.round(left)}px, ${Math.round(top)}px, 0)`
  }

  const rasterPromise = rasterizeBand(area).then((result) => {
    raster = result
    if (lastPointer && !signal.aborted) {
      updatePreview(
        lastPointer.clientX,
        lastPointer.clientY,
        lastPointer.target
      )
    }
    return result
  })

  const sample = await new Promise<BandPoint | null>((resolve) => {
    const listeners = new AbortController()
    const options = { capture: true, signal: listeners.signal }
    const finish = (point: BandPoint | null) => {
      listeners.abort()
      signal.removeEventListener("abort", cancel)
      badge.remove()
      area.style.removeProperty("--eyedropper-cursor")
      delete area.dataset.samplingColor
      resolve(point)
    }
    const cancel = () => finish(null)
    signal.addEventListener("abort", cancel, { once: true })
    area.style.setProperty("--eyedropper-cursor", EYEDROPPER_CURSOR)
    area.dataset.samplingColor = ""
    window.addEventListener(
      "pointermove",
      (event) => {
        lastPointer = {
          clientX: event.clientX,
          clientY: event.clientY,
          target: event.target,
        }
        updatePreview(event.clientX, event.clientY, event.target)
      },
      options
    )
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
        const point = bandPoint(area, event.clientX, event.clientY)
        if (!point) return
        finish(point)
        trigger.focus()
      },
      options
    )
  })
  if (!sample || signal.aborted) return null

  // Resolves at once when the band was already rasterized.
  const readyRaster = await rasterPromise
  if (readyRaster) {
    return sampleFromRaster(readyRaster, sample.x, sample.y).color
  }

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
