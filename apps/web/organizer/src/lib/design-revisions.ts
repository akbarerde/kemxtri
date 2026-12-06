import { OrganizerRequestError } from "./organizer"
import { artworkTooLarge, pngDataUrl, toErrorCode } from "./design-proof"
import type { DesignErrorCode, LayerInput, RenderResult } from "./design-proof"

const base = "/api/organizer/designs"

export type Decision = { actorId: string; decidedAtMs: number }

/** One stored revision of a design, as Core reports it. */
export type Revision = {
  id: string
  designId: string
  seq: number
  templateRevisionId: string
  /** `assumed` until production measures the template. */
  templateCalibration: "assumed" | "calibrated"
  quantity: number
  number: boolean
  qr: boolean
  designSha256: string
  templateSha256: string
  assetSha256: string | null
  previewSha256: string
  pdfSha256: string
  createdAtMs: number
  organizerApproval: Decision | null
  studioReview: Decision | null
}

async function problem(response: Response): Promise<DesignErrorCode> {
  const body: { code?: string } | null = await response.json().catch(() => null)
  return toErrorCode(body?.code)
}

export async function listRevisions(
  designId: string
): Promise<Array<Revision>> {
  const response = await fetch(`${base}/${designId}/revisions`)
  if (!response.ok) throw new OrganizerRequestError(response.status)
  return (await response.json()) as Array<Revision>
}

export async function createDesign(input: {
  organizerId: string
  activityId: string
  variantId: string
}): Promise<{ id: string } | { error: DesignErrorCode }> {
  const response = await fetch(base, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(input),
    redirect: "error",
  })
  return response.ok
    ? ((await response.json()) as { id: string })
    : { error: await problem(response) }
}

async function sha256Hex(bytes: ArrayBuffer) {
  const digest = await crypto.subtle.digest("SHA-256", bytes)
  return Array.from(new Uint8Array(digest), (byte) =>
    byte.toString(16).padStart(2, "0")
  ).join("")
}

/** The stored PNG, checked against the hash the approval will bind to. */
export async function fetchPreview(
  revision: Revision
): Promise<{ image: string } | { error: DesignErrorCode }> {
  const response = await fetch(
    `${base}/${revision.designId}/revisions/${revision.id}/preview.png`,
    { redirect: "error" }
  )
  if (!response.ok) return { error: await problem(response) }
  const png = await response.blob()
  if ((await sha256Hex(await png.arrayBuffer())) !== revision.previewSha256) {
    return { error: "stale" }
  }
  return { image: await pngDataUrl(png) }
}

const sameFile = (a: File, b: File) =>
  a.name === b.name && a.size === b.size && a.lastModified === b.lastModified

/**
 * Stores the artwork once per file, draws a new revision and shows the stored
 * proof. The artwork hash is reused by later revisions of the same design.
 */
export function revisionRenderer(designId: string) {
  let artwork: { file: File; sha256: string } | null = null
  return async function render(
    layers: LayerInput
  ): Promise<RenderResult<{ revision: Revision }>> {
    if (artworkTooLarge(layers.artwork)) return { error: "artwork" }
    // Clearing the file input removes the artwork from the next revision too.
    if (!layers.artwork) artwork = null
    if (
      layers.artwork &&
      !(artwork && sameFile(artwork.file, layers.artwork))
    ) {
      const upload = await fetch(`${base}/${designId}/artwork`, {
        method: "PUT",
        headers: { "Content-Type": "application/octet-stream" },
        body: layers.artwork,
        redirect: "error",
      })
      if (!upload.ok) return { error: await problem(upload) }
      const receipt = (await upload.json()) as { sha256: string }
      artwork = { file: layers.artwork, sha256: receipt.sha256 }
    }
    const response = await fetch(`${base}/${designId}/revisions`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        quantity: layers.quantity,
        artwork: artwork ? { sha256: artwork.sha256, fit: layers.fit } : null,
        number: layers.number,
        qr: layers.qr,
      }),
      redirect: "error",
    })
    if (!response.ok) return { error: await problem(response) }
    const revision = (await response.json()) as Revision
    const preview = await fetchPreview(revision)
    return "error" in preview ? preview : { image: preview.image, revision }
  }
}

export async function approveRevision(
  revision: Revision
): Promise<Revision | { error: DesignErrorCode }> {
  const response = await fetch(
    `${base}/${revision.designId}/revisions/${revision.id}/approval`,
    {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        designSha256: revision.designSha256,
        templateSha256: revision.templateSha256,
        assetSha256: revision.assetSha256,
        previewSha256: revision.previewSha256,
        pdfSha256: revision.pdfSha256,
      }),
      redirect: "error",
    }
  )
  return response.ok
    ? ((await response.json()) as Revision)
    : { error: await problem(response) }
}
