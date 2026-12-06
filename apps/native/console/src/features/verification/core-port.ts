/**
 * The verification queue on Core. Console sends its session token; Core checks the
 * staff grant on every call, so a lead sees every round, a reviewer only the rounds
 * assigned to them, and a proof opens only for the assigned reviewer.
 */
import {
  clientConfig,
  requestHeaders,
  whenConfigured,
} from "@kemxtri/api-client"

import { fromCore } from "./queue"
import type {
  CoreQueue,
  Outcome,
  RoundProof,
  VerificationQueueSnapshot,
} from "./queue"

const base = "/api/v1/organizer-verification"

export class VerificationRequestError extends Error {
  constructor(readonly status: number) {
    super(`The verification request failed with status ${status}.`)
  }
}

export interface Reviewer {
  id: string
  name: string
}

async function request(path: string, init: RequestInit = {}) {
  await whenConfigured()
  const config = clientConfig()
  const headers = requestHeaders(config)
  if (init.body) headers.set("content-type", "application/json")
  const response = await (config.fetch ?? fetch)(
    `${config.baseUrl}${base}${path}`,
    {
      ...init,
      headers,
      redirect: "error",
      signal: AbortSignal.timeout(30_000),
    }
  )
  if (response.status === 401) config.onSignedOut()
  if (!response.ok) throw new VerificationRequestError(response.status)
  return response
}

export async function readQueue(): Promise<VerificationQueueSnapshot> {
  const response = await request("/queue")
  return fromCore((await response.json()) as CoreQueue)
}

export async function readReviewers(): Promise<Array<Reviewer>> {
  const response = await request("/reviewers")
  return ((await response.json()) as { reviewers: Array<Reviewer> }).reviewers
}

function roundPath(applicationId: string, round: number) {
  return `/applications/${encodeURIComponent(applicationId)}/rounds/${round}`
}

export async function assignReviewer(
  applicationId: string,
  round: number,
  reviewer: string
) {
  await request(`${roundPath(applicationId, round)}/reviewer`, {
    method: "PUT",
    body: JSON.stringify({ reviewer }),
  })
}

export async function decideRound(
  applicationId: string,
  round: number,
  outcome: Outcome,
  reason: string
) {
  await request(`${roundPath(applicationId, round)}/decision`, {
    method: "POST",
    body: JSON.stringify({ outcome, reason }),
  })
}

const extensions: Record<string, string> = {
  "application/pdf": ".pdf",
  "image/jpeg": ".jpg",
  "image/png": ".png",
}

/** Saves a proof the assigned reviewer opened. Core logs the read. */
export async function downloadProof(applicationId: string, proof: RoundProof) {
  const response = await request(
    `/applications/${encodeURIComponent(applicationId)}/documents/${encodeURIComponent(proof.id)}`
  )
  const url = URL.createObjectURL(await response.blob())
  const link = document.createElement("a")
  link.href = url
  // The extension lets the reviewer's system open it with the right program.
  link.download = `${proof.kind}-${proof.id.slice(0, 8)}${extensions[proof.mediaType] ?? ""}`
  link.hidden = true
  document.body.append(link)
  link.click()
  // Some webviews start the save after the click returns.
  setTimeout(() => {
    link.remove()
    URL.revokeObjectURL(url)
  }, 10_000)
}
