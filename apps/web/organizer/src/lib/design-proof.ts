const endpoint = "/api/fixtures/f03-02/preview"
const maxArtworkBytes = 5 * 1024 * 1024

export type FixtureDraft = {
  quantity: number
  number: {
    prefix: string
    start_from: number
    digits: number
    rect: { x_mm: number; y_mm: number; width_mm: number; height_mm: number }
    size_pt: number
    rgb: Array<number>
  }
  qr: {
    prefix: string
    uid_digits: number
    x_mm: number
    y_mm: number
    size_mm: number
    rgb: Array<number>
  }
}

export const fitOptions = ["exact", "fit", "fill"] as const
export type ArtworkFit = (typeof fitOptions)[number]

const errorCodes = [
  "capacity",
  "prefix",
  "numberZone",
  "qrZone",
  "artwork",
  "invalid",
  "unavailable",
] as const
type FixtureError = (typeof errorCodes)[number]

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

export function fixtureRequest(
  form: FormData,
  enabled: { number: boolean; qr: boolean },
  fit: ArtworkFit
) {
  const text = (key: string) => String(form.get(key) ?? "")
  const num = (key: string) => Number(text(key))
  const draft = {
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
  }
  const request = new FormData()
  request.set("design", JSON.stringify(draft))
  const artwork = form.get("artwork")
  if (artwork instanceof File && artwork.name) request.set("artwork", artwork)
  return request
}

export async function renderDesignFixture(
  body: FormData
): Promise<{ image: string } | { error: FixtureError }> {
  const artwork = body.get("artwork")
  if (
    artwork instanceof File &&
    (artwork.size === 0 || artwork.size > maxArtworkBytes)
  ) {
    return { error: "artwork" }
  }
  const response = await fetch(endpoint, {
    method: "POST",
    body,
    signal: AbortSignal.timeout(20_000),
    redirect: "error",
  })
  if (response.ok && response.headers.get("content-type") === "image/png") {
    const png = await response.blob()
    const image = await new Promise<string>((resolve, reject) => {
      const reader = new FileReader()
      reader.onload = () => resolve(reader.result as string)
      reader.onerror = () => reject(reader.error)
      reader.readAsDataURL(png)
    })
    return { image }
  }
  const problem: { code?: string } | null = await response
    .json()
    .catch(() => null)
  const error = errorCodes.find((code) => code === problem?.code)
  return { error: error ?? "unavailable" }
}
