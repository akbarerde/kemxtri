const endpoint = "/api/fixtures/f03-02/preview"
export const maxArtworkBytes = 5 * 1024 * 1024

export type NumberLayer = {
  prefix: string
  start_from: number
  digits: number
  rect: { x_mm: number; y_mm: number; width_mm: number; height_mm: number }
  size_pt: number
  rgb: Array<number>
}

export type QrLayer = {
  prefix: string
  uid_digits: number
  x_mm: number
  y_mm: number
  size_mm: number
  rgb: Array<number>
}

export type FixtureDraft = {
  quantity: number
  number: NumberLayer
  qr: QrLayer
}

export const fitOptions = ["exact", "fit", "fill"] as const
export type ArtworkFit = (typeof fitOptions)[number]

/** What the editor form holds when the person asks for a preview. */
export type LayerInput = {
  quantity: number
  number: NumberLayer | null
  qr: QrLayer | null
  fit: ArtworkFit
  artwork: File | null
}

export const errorCodes = [
  "capacity",
  "prefix",
  "numberZone",
  "qrZone",
  "artwork",
  "invalid",
  "unavailable",
  "stale",
  "forbidden",
  "signedOut",
  "template",
  "features",
] as const
export type DesignErrorCode = (typeof errorCodes)[number]

export type RenderResult<TExtra = object> =
  ({ image: string } & TExtra) | { error: DesignErrorCode }

export function toErrorCode(code: unknown): DesignErrorCode {
  return errorCodes.find((known) => known === code) ?? "unavailable"
}

export async function getDesignFixture(): Promise<FixtureDraft | null> {
  try {
    const response = await fetch(endpoint, {
      signal: AbortSignal.timeout(15_000),
    })
    return response.ok ? ((await response.json()) as FixtureDraft) : null
  } catch {
    return null
  }
}

export function rgbHex(channels: Array<number>) {
  return (
    "#" + channels.map((value) => value.toString(16).padStart(2, "0")).join("")
  )
}

function rgb(value: string) {
  return [1, 3, 5].map((index) =>
    Number.parseInt(value.slice(index, index + 2), 16)
  )
}

export function readLayers(
  form: FormData,
  enabled: { number: boolean; qr: boolean },
  fit: ArtworkFit
): LayerInput {
  const text = (key: string) => String(form.get(key) ?? "")
  const num = (key: string) => Number(text(key))
  const artwork = form.get("artwork")
  return {
    quantity: num("quantity"),
    number: enabled.number
      ? {
          prefix: text("number-prefix"),
          start_from: num("number-start"),
          digits: num("number-digits"),
          rect: {
            x_mm: num("number-x"),
            y_mm: num("number-y"),
            width_mm: num("number-width"),
            height_mm: num("number-height"),
          },
          size_pt: num("number-size"),
          rgb: rgb(text("number-color")),
        }
      : null,
    qr: enabled.qr
      ? {
          prefix: text("qr-prefix"),
          uid_digits: num("qr-digits"),
          x_mm: num("qr-x"),
          y_mm: num("qr-y"),
          size_mm: num("qr-size"),
          rgb: rgb(text("qr-color")),
        }
      : null,
    fit,
    artwork: artwork instanceof File && artwork.name ? artwork : null,
  }
}

/** A PNG as a data URL, so the preview stays visible after the response ends. */
export async function pngDataUrl(png: Blob) {
  return new Promise<string>((resolve, reject) => {
    const reader = new FileReader()
    reader.onload = () => resolve(reader.result as string)
    reader.onerror = () => reject(reader.error)
    reader.readAsDataURL(png)
  })
}

export function artworkTooLarge(artwork: File | null) {
  return (
    artwork !== null && (artwork.size === 0 || artwork.size > maxArtworkBytes)
  )
}

export async function renderDesignFixture(
  layers: LayerInput
): Promise<RenderResult> {
  if (artworkTooLarge(layers.artwork)) return { error: "artwork" }
  const { artwork, ...draft } = layers
  const body = new FormData()
  body.set("design", JSON.stringify(draft))
  if (artwork) body.set("artwork", artwork)
  const response = await fetch(endpoint, {
    method: "POST",
    body,
    signal: AbortSignal.timeout(20_000),
    redirect: "error",
  })
  if (response.ok && response.headers.get("content-type") === "image/png") {
    return { image: await pngDataUrl(await response.blob()) }
  }
  const problem: { code?: string } | null = await response
    .json()
    .catch(() => null)
  return { error: toErrorCode(problem?.code) }
}
