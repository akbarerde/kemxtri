// The Personal and Organization application, read from and written to Core.
// The account comes from the session. The organizer in the URL only names which
// membership Core checks, and Core answers for the application it stores for that
// organizer. Nothing here keeps documents or numbers in the browser: a proof goes
// to Core as soon as the person saves, and a submitted summary is shown only after
// Core confirms the round.

import {
  AttachmentRejected,
  StaleApplication,
  attachmentMediaType,
  onboardingFields,
} from "./onboarding.ts"
import type {
  AttachmentIssue,
  AttachmentKind,
  OnboardingDraft,
  OnboardingField,
} from "./onboarding.ts"
import { applicationStatuses } from "./organizers.ts"
import type { ApplicationStatus } from "./organizers.ts"
import type {
  OnboardingScope,
  OnboardingSnapshot,
  OnboardingSubmission,
  OnboardingTransport,
} from "./onboarding-application.ts"

const uuid = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/
const documentKinds: ReadonlyArray<AttachmentKind> = [
  "identity",
  "bank",
  "tax",
  "nib",
]
const allFields: ReadonlyArray<OnboardingField> = [
  ...new Set([...onboardingFields.PERSONAL, ...onboardingFields.ORGANIZATION]),
]

/** A failed request to Core, with its HTTP status. */
export class VerificationError extends Error {
  readonly status: number
  constructor(status: number) {
    super(`Application request failed (${status})`)
    this.status = status
  }
}

export type VerificationRound = {
  round: number
  submittedAt: string
  reviewDueAt: string
  maskedTaxId: string
  maskedAccountNumber: string
  /** The reviewer's decision on this round. Null until there is one. */
  decision: RoundDecision | null
}

export type RoundDecision = {
  outcome: "approved" | "revision_required" | "rejected"
  reason: string
  decidedAt: string
}

/** The reason of the newest decision, which is what a correction asks for. */
export function correctionOf(form: VerificationForm): RoundDecision | null {
  if (form.status !== "revision_required") return null
  for (let at = form.rounds.length - 1; at >= 0; at -= 1) {
    const decision = form.rounds[at]?.decision
    if (decision) return decision
  }
  return null
}

export type VerificationForm = {
  organizerId: string
  applicationId: string
  kind: "personal" | "organization"
  status: ApplicationStatus
  version: number
  editable: boolean
  fields: Record<OnboardingField, string>
  profileVersion: number | null
  accessGranted: boolean
  documents: ReadonlyArray<{ id: string; kind: AttachmentKind }>
  contact: {
    address: string
    city: string
    postalCode: string
    phone: string
    profileVersion: number
  } | null
  submission: VerificationRound | null
  /** Every submitted round, oldest first. Empty from a Core without round results. */
  rounds: ReadonlyArray<VerificationRound>
  maxAttachmentBytes: number
}

function record(value: unknown): Record<string, unknown> {
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    throw new VerificationError(502)
  }
  return value as Record<string, unknown>
}

function text(value: unknown) {
  if (typeof value !== "string") throw new VerificationError(502)
  return value
}

function count(value: unknown, minimum: number) {
  if (!Number.isSafeInteger(value) || (value as number) < minimum) {
    throw new VerificationError(502)
  }
  return value as number
}

function id(value: unknown) {
  const found = text(value)
  if (!uuid.test(found)) throw new VerificationError(502)
  return found
}

function documentKind(value: unknown) {
  const found = documentKinds.find((kind) => kind === value)
  if (!found) throw new VerificationError(502)
  return found
}

const outcomes = ["approved", "revision_required", "rejected"] as const

/** A decision needs all three parts. A Core that sends none has no decision yet. */
function parseDecision(round: Record<string, unknown>): RoundDecision | null {
  if (round.outcome == null) return null
  const outcome = outcomes.find((known) => known === round.outcome)
  if (!outcome) throw new VerificationError(502)
  return {
    outcome,
    reason: text(round.reason),
    decidedAt: text(round.decidedAt),
  }
}

function parseRound(value: unknown): VerificationRound | null {
  if (value === null) return null
  const round = record(value)
  return {
    round: count(round.round, 1),
    submittedAt: text(round.submittedAt),
    reviewDueAt: text(round.reviewDueAt),
    maskedTaxId: text(round.maskedTaxId),
    maskedAccountNumber: text(round.maskedAccountNumber),
    decision: parseDecision(round),
  }
}

/** Accepts only a well-formed Core answer. Anything else is a failed request. */
export function parseForm(body: unknown): VerificationForm {
  const form = record(body)
  const kind = form.kind
  const status = applicationStatuses.find((known) => known === form.status)
  if ((kind !== "personal" && kind !== "organization") || !status) {
    throw new VerificationError(502)
  }
  const fields = record(form.fields)
  const contact = form.contact === null ? null : record(form.contact)
  if (typeof form.editable !== "boolean") throw new VerificationError(502)
  if (typeof form.accessGranted !== "boolean") throw new VerificationError(502)
  if (!Array.isArray(form.documents)) throw new VerificationError(502)
  return {
    organizerId: id(form.organizerId),
    applicationId: id(form.applicationId),
    kind,
    status,
    version: count(form.version, 0),
    editable: form.editable,
    fields: Object.fromEntries(
      allFields.map((field) => [field, text(fields[field])])
    ) as Record<OnboardingField, string>,
    profileVersion:
      form.profileVersion === null ? null : count(form.profileVersion, 0),
    accessGranted: form.accessGranted,
    documents: form.documents.map((entry: unknown) => {
      const document = record(entry)
      return { id: id(document.id), kind: documentKind(document.kind) }
    }),
    contact: contact && {
      address: text(contact.address),
      city: text(contact.city),
      postalCode: text(contact.postalCode),
      phone: text(contact.phone),
      profileVersion: count(contact.profileVersion, 0),
    },
    submission: parseRound(form.submission),
    rounds: Array.isArray(form.rounds)
      ? form.rounds.map((entry: unknown) => {
          const round = parseRound(entry)
          if (!round) throw new VerificationError(502)
          return round
        })
      : [],
    maxAttachmentBytes: count(form.maxAttachmentBytes, 1),
  }
}

const upper = {
  personal: "PERSONAL",
  organization: "ORGANIZATION",
} as const

export function applicationScope(
  form: VerificationForm,
  userId: string
): OnboardingScope {
  return {
    userId,
    organizerId: form.organizerId,
    applicationId: form.applicationId,
    kind: upper[form.kind],
  }
}

export function submissionOf(
  scope: OnboardingScope,
  round: VerificationRound
): OnboardingSubmission {
  return {
    scope,
    status: "submitted",
    submittedAt: round.submittedAt,
    reviewDueAt: round.reviewDueAt,
    maskedTaxId: round.maskedTaxId,
    maskedAccountNumber: round.maskedAccountNumber,
    decision: round.decision ?? undefined,
  }
}

/**
 * What the page renders: the stored draft once there is one, otherwise the contact
 * Core offers from the owner's profile. A submitted application shows its round and
 * masked summary. Without a round (an approved legacy profile) there is nothing to
 * render but the status.
 */
export function snapshotOf(
  form: VerificationForm,
  userId: string,
  verifiedEmail: string
): OnboardingSnapshot | undefined {
  const scope = applicationScope(form, userId)
  if (!form.editable) {
    return form.submission
      ? {
          ...submissionOf(scope, form.submission),
          applicationStatus: form.status,
        }
      : undefined
  }
  const keys = onboardingFields[scope.kind]
  const draft: OnboardingDraft | undefined =
    form.version > 0
      ? {
          kind: scope.kind,
          fields: Object.fromEntries(
            keys.map((field) => [field, form.fields[field]])
          ),
          accessGranted: form.accessGranted,
          attachments: [...new Set(form.documents.map(({ kind }) => kind))],
          profileVersion: form.profileVersion ?? undefined,
        }
      : undefined
  return {
    scope,
    status: "draft",
    maxAttachmentBytes: form.maxAttachmentBytes,
    draft,
    contact: form.contact ?? undefined,
    verifiedEmail,
  }
}

function base(organizerId: string) {
  return `/api/v1/organizers/${encodeURIComponent(organizerId)}`
}

async function request(
  send: typeof fetch,
  url: string,
  init: RequestInit = {}
): Promise<unknown> {
  const response = await send(url, {
    credentials: "same-origin",
    redirect: "error",
    ...init,
  })
  if (response.status === 409) throw new StaleApplication()
  if (!response.ok) throw new VerificationError(response.status)
  return response.json()
}

export async function loadVerification(
  organizerId: string,
  applicationId?: string,
  send: typeof fetch = fetch
) {
  const query = applicationId
    ? `?applicationId=${encodeURIComponent(applicationId)}`
    : ""
  return parseForm(
    await request(send, `${base(organizerId)}/verification${query}`)
  )
}

const documentIssues: Readonly<Record<string, AttachmentIssue>> = {
  "error.organizer.document.empty": "empty",
  "error.organizer.document.tooLarge": "tooLarge",
  "error.organizer.document.unsupported": "unsupported",
  "error.organizer.document.invalid": "invalid",
}

async function uploadDocument(
  send: typeof fetch,
  scope: OnboardingScope,
  kind: AttachmentKind,
  file: File
) {
  const mediaType = file.type || attachmentMediaType(file.name)
  const response = await send(
    `${base(scope.organizerId)}/verification/documents/${kind}?applicationId=${encodeURIComponent(scope.applicationId)}`,
    {
      method: "PUT",
      credentials: "same-origin",
      redirect: "error",
      headers: mediaType ? { "Content-Type": mediaType } : {},
      body: file,
    }
  )
  if (response.status === 413) throw new AttachmentRejected(kind, "tooLarge")
  if (!response.ok) {
    const problem = await response.json().catch(() => undefined)
    const key = typeof problem?.key === "string" ? problem.key : ""
    if (response.status === 422 && Object.hasOwn(documentIssues, key))
      throw new AttachmentRejected(kind, documentIssues[key])
    throw new VerificationError(response.status)
  }
  const receipt = record(await response.json())
  if (documentKind(receipt.kind) !== kind) throw new VerificationError(502)
  return { id: id(receipt.id), kind }
}

/**
 * Writes through Core in the order Core needs: the answers first (and their
 * version), then each chosen proof, then the submit. It reports proofs only after
 * Core stored them and a submission only after Core recorded the round.
 */
export function coreTransport(
  initial: Pick<VerificationForm, "version" | "documents">,
  send: typeof fetch = fetch
): OnboardingTransport {
  let version = initial.version
  const stored = new Map(
    initial.documents.map((entry) => [entry.kind, entry.id])
  )
  return async ({ scope, draft, files, intent }) => {
    const path = base(scope.organizerId)
    const saved = parseForm(
      await request(send, `${path}/verification`, {
        method: "PATCH",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          applicationId: scope.applicationId,
          version,
          fields: draft.fields,
          accessGranted: draft.accessGranted,
          profileVersion: draft.profileVersion ?? null,
        }),
      })
    )
    version = saved.version
    stored.clear()
    for (const entry of saved.documents) stored.set(entry.kind, entry.id)
    for (const [kind, file] of Object.entries(files) as Array<
      [AttachmentKind, File]
    >) {
      const receipt = await uploadDocument(send, scope, kind, file)
      stored.set(receipt.kind, receipt.id)
    }
    if (intent === "submit") {
      const round = parseForm(
        await request(send, `${path}/submit-verification`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ applicationId: scope.applicationId }),
        })
      ).submission
      if (!round) throw new VerificationError(502)
      return submissionOf(scope, round)
    }
    return {
      scope,
      status: "draft",
      documents: [...stored].map(([kind, receiptId]) => ({
        id: receiptId,
        kind,
      })),
    }
  }
}
