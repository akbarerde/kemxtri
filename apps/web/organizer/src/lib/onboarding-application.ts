import { draftFromProfile, requiredAttachments } from "./onboarding.ts"
import type { ApplicationStatus } from "./organizers.ts"
import type { RoundDecision } from "./verification.ts"
import type {
  AttachmentKind,
  OnboardingDraft,
  OrganizerKind,
  SelectedAttachments,
} from "./onboarding"

// Frontend values normalized by the Organizer adapter from an authorized Core response.
export type OnboardingScope = Readonly<{
  userId: string
  organizerId: string
  applicationId: string
  kind: OrganizerKind
}>

type ContactPrefill = Omit<
  Parameters<typeof draftFromProfile>[1],
  "version"
> & {
  profileVersion: number
}

export type OnboardingSubmission = {
  scope: OnboardingScope
  status: "submitted"
  /** Where the application stands now, when it is being shown again later. */
  applicationStatus?: ApplicationStatus
  submittedAt: string
  reviewDueAt: string
  maskedTaxId: string
  maskedAccountNumber: string
  /** The reviewer's decision on the round, once there is one. */
  decision?: RoundDecision
}

type OnboardingDraftSnapshot = {
  scope: OnboardingScope
  status: "draft"
  maxAttachmentBytes: number
  draft?: OnboardingDraft
  contact?: ContactPrefill
  verifiedEmail?: string
}

export type OnboardingSnapshot = OnboardingDraftSnapshot | OnboardingSubmission

type OnboardingWrite = {
  scope: OnboardingScope
  draft: OnboardingDraft
  files: SelectedAttachments
  intent: "draft" | "submit"
}

type DocumentReceipt = { id: string; kind: AttachmentKind }

type OnboardingWriteResult =
  | {
      scope: OnboardingScope
      status: "draft"
      documents: ReadonlyArray<DocumentReceipt>
    }
  | OnboardingSubmission

export type OnboardingTransport = (
  write: OnboardingWrite
) => Promise<OnboardingWriteResult>

export function sameOnboardingScope(
  expected: OnboardingScope,
  actual: OnboardingScope
) {
  return (
    expected.userId === actual.userId &&
    expected.organizerId === actual.organizerId &&
    expected.applicationId === actual.applicationId &&
    expected.kind === actual.kind
  )
}

export function initialOnboardingDraft(
  snapshot: OnboardingDraftSnapshot
): OnboardingDraft {
  if (snapshot.draft) return snapshot.draft
  if (snapshot.contact) {
    return draftFromProfile(
      snapshot.scope.kind,
      { ...snapshot.contact, version: snapshot.contact.profileVersion },
      snapshot.verifiedEmail
    )
  }
  return {
    kind: snapshot.scope.kind,
    fields: { email: snapshot.verifiedEmail },
    accessGranted: false,
    attachments: [],
  }
}

const maskedNumber = /^\*+[0-9]{0,4}$/
const zonedTimestamp =
  /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d+)?(?:Z|[+-]\d{2}:\d{2})$/

export function validOnboardingSubmission(submission: OnboardingSubmission) {
  return (
    zonedTimestamp.test(submission.submittedAt) &&
    zonedTimestamp.test(submission.reviewDueAt) &&
    Date.parse(submission.reviewDueAt) > Date.parse(submission.submittedAt) &&
    maskedNumber.test(submission.maskedTaxId) &&
    maskedNumber.test(submission.maskedAccountNumber)
  )
}

export async function persistOnboarding(
  transport: OnboardingTransport,
  write: OnboardingWrite
) {
  if (write.draft.kind !== write.scope.kind) {
    throw new Error("Organizer application scope changed")
  }
  const result = await transport(write)
  if (!sameOnboardingScope(write.scope, result.scope)) {
    throw new Error("Organizer application scope changed")
  }
  if (write.intent === "submit") {
    if (result.status === "submitted" && validOnboardingSubmission(result))
      return result
  } else if (result.status === "draft") {
    const allowed: ReadonlyArray<AttachmentKind> =
      requiredAttachments[write.scope.kind]
    if (
      Array.isArray(result.documents) &&
      result.documents.every(
        ({ id, kind }) =>
          typeof id === "string" && id.trim() && allowed.includes(kind)
      )
    ) {
      return {
        status: "draft" as const,
        attachments: [...new Set(result.documents.map(({ kind }) => kind))],
      }
    }
  }
  throw new Error("Organizer application was not confirmed")
}
